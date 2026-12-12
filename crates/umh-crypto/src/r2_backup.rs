//! Automated Encrypted `UMHENCB1` Backup Push & Retention Pruning for Cloudflare R2 (`Subphase 2.2.2`).
//!
//! Uploads strictly verified Argon2id + ChaCha20-Poly1305 encrypted `.umh-backup.enc` archives
//! (`UMHENCB1` magic header required) to S3-compatible Cloudflare R2 buckets using AWS SigV4,
//! enforces rolling retention pruning and Free-Tier byte ceilings (`<= 9.5 GB`), and never
//! permits unencrypted SQLite or `identity.seed` material to leave the node.

#![forbid(unsafe_code)]

use crate::backup::is_encrypted_backup_archive;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use umh_core::error::UMHError;

/// Default key prefix inside the R2 bucket for encrypted host backups.
pub const DEFAULT_R2_BACKUP_PREFIX: &str = "backups/";

/// Default number of rolling encrypted backup snapshots retained in R2.
pub const DEFAULT_R2_BACKUP_RETENTION: usize = 7;

/// Default aggregate byte quota allocated to R2 encrypted backups (`2 GB` inside the `10 GB` Free Tier).
pub const DEFAULT_R2_BACKUP_MAX_TOTAL_BYTES: u64 = 2_000_000_000;

/// Absolute Cloudflare R2 Free Tier safety ceiling across backups (`9.5 GB`).
pub const MAX_R2_FREE_TIER_BYTES: u64 = 9_500_000_000;

const EMPTY_SHA256_HEX: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let (blocks, _) = padded.as_chunks::<64>();
    for block in blocks {
        let mut w = [0u32; 64];
        let (word_bytes, _) = block.as_chunks::<4>();
        for (i, chunk) in word_bytes.iter().enumerate() {
            w[i] = u32::from_be_bytes(*chunk);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut normalized_key = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        normalized_key[..32].copy_from_slice(&hashed);
    } else {
        normalized_key[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= normalized_key[i];
        opad[i] ^= normalized_key[i];
    }

    let mut inner = Vec::with_capacity(64 + data.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(data);
    let inner_hash = sha256(&inner);

    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

fn hex_lower(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

fn format_amz_utc(unix_secs: u64) -> (String, String) {
    let secs_of_day = unix_secs % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    let z = (unix_secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);

    let date_stamp = format!("{year:04}{month:02}{day:02}");
    let amz_date = format!("{date_stamp}T{hour:02}{minute:02}{second:02}Z");
    (date_stamp, amz_date)
}

fn percent_encode_component(raw: &str, encode_slash: bool) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        let is_unreserved = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~')
            || (!encode_slash && b == b'/');
        if is_unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            let upper = hex::encode_upper([b]);
            out.push_str(&upper);
        }
    }
    out
}

fn derive_sigv4_signing_key(
    secret: &str,
    date_stamp: &str,
    region: &str,
    service: &str,
) -> [u8; 32] {
    let k_secret = format!("AWS4{secret}");
    let k_date = hmac_sha256(k_secret.as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, service.as_bytes());
    hmac_sha256(&k_service, b"aws4_request")
}

/// Configuration for automated encrypted `UMHENCB1` backup offload to Cloudflare R2.
#[derive(Debug, Clone)]
pub struct R2BackupConfig {
    /// S3 API endpoint URL (e.g. `https://<account_id>.r2.cloudflarestorage.com`).
    pub endpoint: String,
    /// Target R2 bucket name.
    pub bucket: String,
    /// AWS SigV4 region (`"auto"` for Cloudflare R2).
    pub region: String,
    /// R2 S3 access key ID.
    pub access_key_id: String,
    /// R2 S3 secret access key.
    pub secret_access_key: String,
    /// Key prefix for encrypted backups inside the bucket (normalized with trailing `/`).
    pub prefix: String,
    /// Rolling number of encrypted `.umh-backup.enc` objects retained in R2.
    pub retention_count: usize,
    /// Aggregate byte ceiling enforced across R2 backups (`<= 9.5 GB` Free Tier guard).
    pub max_total_bytes: u64,
}

impl R2BackupConfig {
    /// Reads R2 encrypted backup settings from environment variables.
    ///
    /// Returns `None` if `UMH_R2_BACKUP_ENABLED=false`, or if `UMH_R2_BUCKET`,
    /// `UMH_R2_ACCESS_KEY_ID`, `UMH_R2_SECRET_ACCESS_KEY`, or endpoint/account ID are unset.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        if let Ok(flag) = env::var("UMH_R2_BACKUP_ENABLED") {
            let trimmed = flag.trim().to_ascii_lowercase();
            if matches!(trimmed.as_str(), "0" | "false" | "no" | "off") {
                return None;
            }
        }

        let bucket = env::var("UMH_R2_BUCKET")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let access_key_id = env::var("UMH_R2_ACCESS_KEY_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let secret_access_key = env::var("UMH_R2_SECRET_ACCESS_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;

        let endpoint = env::var("UMH_R2_ENDPOINT")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                env::var("UMH_R2_ACCOUNT_ID")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .map(|acct| format!("https://{acct}.r2.cloudflarestorage.com"))
            })?;

        let region = env::var("UMH_R2_REGION")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "auto".to_string());

        let raw_prefix = env::var("UMH_R2_BACKUP_PREFIX")
            .ok()
            .map(|s| s.trim().trim_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_R2_BACKUP_PREFIX.trim_end_matches('/').to_string());
        let prefix = format!("{raw_prefix}/");

        let retention_count = env::var("UMH_R2_BACKUP_RETENTION_COUNT")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .or_else(|| {
                env::var("UMH_BACKUP_RETENTION_COUNT")
                    .ok()
                    .and_then(|s| s.trim().parse::<usize>().ok())
            })
            .unwrap_or(DEFAULT_R2_BACKUP_RETENTION)
            .max(1);

        let max_total_bytes = env::var("UMH_R2_BACKUP_MAX_TOTAL_BYTES")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(DEFAULT_R2_BACKUP_MAX_TOTAL_BYTES)
            .clamp(1024, MAX_R2_FREE_TIER_BYTES);

        Some(Self {
            endpoint,
            bucket,
            region,
            access_key_id,
            secret_access_key,
            prefix,
            retention_count,
            max_total_bytes,
        })
    }

    fn endpoint_scheme_and_host(&self) -> Result<(&str, &str), UMHError> {
        let trimmed = self.endpoint.trim_end_matches('/');
        let (scheme, rest) = trimmed.split_once("://").ok_or_else(|| {
            UMHError::Config("UMH_R2_ENDPOINT must include http:// or https://".to_string())
        })?;
        let host = rest.split('/').next().unwrap_or("");
        if host.is_empty() {
            return Err(UMHError::Config("Invalid UMH_R2_ENDPOINT host".to_string()));
        }
        Ok((scheme, host))
    }
}

/// Object entry parsed from an S3/R2 `ListObjectsV2` response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct R2BackupObject {
    /// Full S3 object key inside the bucket.
    pub key: String,
    /// Object size in bytes.
    pub size_bytes: u64,
    /// ISO-8601 `LastModified` timestamp string reported by S3/R2.
    pub last_modified: String,
}

/// Summary report produced after uploading an `UMHENCB1` backup and pruning expired R2 objects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct R2BackupPushReport {
    /// R2 bucket storing the encrypted snapshot.
    pub bucket: String,
    /// Uploaded R2 object key (`<prefix><filename>`).
    pub object_key: String,
    /// Uploaded encrypted archive size in bytes.
    pub uploaded_bytes: u64,
    /// Object keys deleted from R2 due to retention count or quota pruning.
    pub pruned_keys: Vec<String>,
    /// Number of `.umh-backup.enc` snapshots remaining under `prefix`.
    pub retained_count: usize,
    /// Total bytes consumed by retained `.umh-backup.enc` objects under `prefix`.
    pub total_backup_bytes: u64,
}

fn sanitize_backup_filename(raw: &str) -> Result<String, UMHError> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    if base.is_empty() || base.contains("..") {
        return Err(UMHError::Crypto(
            "Invalid encrypted backup filename for R2 upload".to_string(),
        ));
    }
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if !clean.ends_with(".umh-backup.enc") {
        Ok(format!("{clean}.umh-backup.enc"))
    } else {
        Ok(clean)
    }
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)?;
    Some(block[start..start + end].trim().to_string())
}

/// Parses S3 `ListObjectsV2` XML into `.umh-backup.enc` entries sorted newest-first.
#[must_use]
pub fn parse_list_objects_v2_backups(xml: &str, prefix: &str) -> Vec<R2BackupObject> {
    let mut items = Vec::new();
    let mut cursor = xml;
    while let Some(open_idx) = cursor.find("<Contents>") {
        let rest = &cursor[open_idx + "<Contents>".len()..];
        let Some(close_idx) = rest.find("</Contents>") else {
            break;
        };
        let block = &rest[..close_idx];
        cursor = &rest[close_idx + "</Contents>".len()..];

        let Some(key) = extract_xml_tag(block, "Key") else {
            continue;
        };
        if !key.starts_with(prefix) || !key.ends_with(".umh-backup.enc") {
            continue;
        }
        let size_bytes = extract_xml_tag(block, "Size")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let last_modified = extract_xml_tag(block, "LastModified").unwrap_or_default();
        items.push(R2BackupObject {
            key,
            size_bytes,
            last_modified,
        });
    }

    // Newest first so `skip(retention_count)` identifies expired oldest backups deterministically.
    items.sort_by(|a, b| {
        b.last_modified
            .cmp(&a.last_modified)
            .then_with(|| b.key.cmp(&a.key))
    });
    items
}

/// HTTP header pair attached to a SigV4 signed S3/R2 request.
pub type SignedS3Header = (&'static str, String);
/// Signed S3/R2 request tuple: `(full_url, headers)`.
pub type SignedS3Request = (String, Vec<SignedS3Header>);

/// S3-compatible client for uploading `UMHENCB1` backups to Cloudflare R2 and pruning old snapshots.
#[derive(Debug, Clone)]
pub struct R2BackupClient {
    config: R2BackupConfig,
}

impl R2BackupClient {
    /// Creates a new client with explicit R2 backup configuration.
    #[must_use]
    pub fn new(config: R2BackupConfig) -> Self {
        Self { config }
    }

    /// Initializes the client from `UMH_R2_*` environment variables when configured.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        R2BackupConfig::from_env().map(Self::new)
    }

    /// Returns a reference to the active R2 backup configuration.
    #[must_use]
    pub fn config(&self) -> &R2BackupConfig {
        &self.config
    }

    /// Builds an AWS SigV4 signed S3/R2 request `(url, headers)`.
    ///
    /// # Errors
    /// Returns `UMHError::Config` if `UMH_R2_ENDPOINT` is invalid.
    pub fn build_signed_request(
        &self,
        method: &str,
        object_key: Option<&str>,
        query_params: &[(&str, &str)],
        payload: Option<&[u8]>,
        content_type: Option<&str>,
        unix_secs: u64,
    ) -> Result<SignedS3Request, UMHError> {
        let (scheme, host) = self.config.endpoint_scheme_and_host()?;
        let encoded_bucket = percent_encode_component(&self.config.bucket, true);
        let encoded_uri = match object_key {
            Some(key) if !key.trim_start_matches('/').is_empty() => format!(
                "/{encoded_bucket}/{}",
                percent_encode_component(key.trim_start_matches('/'), false)
            ),
            _ => format!("/{encoded_bucket}"),
        };

        let mut sorted_query = BTreeMap::new();
        for (k, v) in query_params {
            sorted_query.insert((*k).to_string(), (*v).to_string());
        }
        let canonical_query = sorted_query
            .iter()
            .map(|(k, v)| {
                format!(
                    "{}={}",
                    percent_encode_component(k, true),
                    percent_encode_component(v, true)
                )
            })
            .collect::<Vec<_>>()
            .join("&");

        let (date_stamp, amz_date) = format_amz_utc(unix_secs);
        let payload_hash = match payload {
            Some(bytes) if !bytes.is_empty() => hex_lower(&sha256(bytes)),
            _ => EMPTY_SHA256_HEX.to_string(),
        };

        let mut canonical_headers_map = BTreeMap::new();
        if let Some(ct) = content_type {
            canonical_headers_map.insert("content-type", ct.to_string());
        }
        canonical_headers_map.insert("host", host.to_string());
        canonical_headers_map.insert("x-amz-content-sha256", payload_hash.clone());
        canonical_headers_map.insert("x-amz-date", amz_date.clone());

        let mut canonical_headers = String::new();
        let mut signed_headers_list = Vec::with_capacity(canonical_headers_map.len());
        for (k, v) in &canonical_headers_map {
            canonical_headers.push_str(k);
            canonical_headers.push(':');
            canonical_headers.push_str(v);
            canonical_headers.push('\n');
            signed_headers_list.push(*k);
        }
        let signed_headers = signed_headers_list.join(";");

        let canonical_request = format!(
            "{method}\n{encoded_uri}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let canonical_hash = hex_lower(&sha256(canonical_request.as_bytes()));
        let scope = format!("{date_stamp}/{}/s3/aws4_request", self.config.region);
        let string_to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{canonical_hash}");
        let signing_key = derive_sigv4_signing_key(
            &self.config.secret_access_key,
            &date_stamp,
            &self.config.region,
            "s3",
        );
        let signature = hex_lower(&hmac_sha256(&signing_key, string_to_sign.as_bytes()));
        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.config.access_key_id
        );

        let full_url = if canonical_query.is_empty() {
            format!("{scheme}://{host}{encoded_uri}")
        } else {
            format!("{scheme}://{host}{encoded_uri}?{canonical_query}")
        };

        let mut headers = vec![
            ("x-amz-date", amz_date),
            ("x-amz-content-sha256", payload_hash),
            ("Authorization", authorization),
        ];
        if let Some(ct) = content_type {
            headers.push(("Content-Type", ct.to_string()));
        }

        Ok((full_url, headers))
    }

    async fn execute_curl(
        &self,
        method: &str,
        url: &str,
        headers: &[(&'static str, String)],
        stdin_payload: Option<&[u8]>,
        timeout_secs: u64,
    ) -> Result<Vec<u8>, UMHError> {
        let mut cmd = Command::new("curl");
        cmd.arg("-fsS")
            .arg("-X")
            .arg(method)
            .arg("--max-time")
            .arg(timeout_secs.to_string());

        if stdin_payload.is_some() {
            cmd.arg("--data-binary").arg("@-");
        }
        for (name, val) in headers {
            cmd.arg("-H").arg(format!("{name}: {val}"));
        }

        cmd.arg(url)
            .stdin(if stdin_payload.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd.spawn().map_err(|e| {
            UMHError::StorageIo(format!("Failed spawning curl for R2 {method}: {e}"))
        })?;

        if let Some(payload) = stdin_payload {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(payload).await.map_err(|e| {
                    UMHError::StorageIo(format!(
                        "Failed streaming payload to curl for R2 {method}: {e}"
                    ))
                })?;
                let _ = stdin.shutdown().await;
            }
        }

        let output = tokio::time::timeout(
            Duration::from_secs(timeout_secs.saturating_add(5)),
            child.wait_with_output(),
        )
        .await
        .map_err(|_| UMHError::StorageIo(format!("R2 {method} request timed out")))?
        .map_err(|e| UMHError::StorageIo(format!("R2 {method} execution failed: {e}")))?;

        if !output.status.success() {
            let err_msg = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(UMHError::StorageIo(format!(
                "R2 {method} returned {}: {err_msg}",
                output.status
            )));
        }

        Ok(output.stdout)
    }

    /// Lists existing `.umh-backup.enc` objects under `config.prefix`, sorted newest-first.
    ///
    /// # Errors
    /// Returns `UMHError` if S3 signing or HTTP execution fails.
    pub async fn list_backups(&self) -> Result<Vec<R2BackupObject>, UMHError> {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let (url, headers) = self.build_signed_request(
            "GET",
            None,
            &[("list-type", "2"), ("prefix", &self.config.prefix)],
            None,
            None,
            now_secs,
        )?;
        let xml_bytes = self.execute_curl("GET", &url, &headers, None, 20).await?;
        let xml = String::from_utf8_lossy(&xml_bytes);
        Ok(parse_list_objects_v2_backups(&xml, &self.config.prefix))
    }

    /// Deletes a single backup object from R2 under `config.prefix`.
    ///
    /// # Errors
    /// Returns `UMHError` if the key does not belong to `config.prefix`, signing fails, or HTTP fails.
    pub async fn delete_backup_object(&self, object_key: &str) -> Result<(), UMHError> {
        if !object_key.starts_with(&self.config.prefix) || !object_key.ends_with(".umh-backup.enc")
        {
            return Err(UMHError::Crypto(format!(
                "Refusing R2 deletion outside encrypted backup prefix: '{object_key}'"
            )));
        }
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let (url, headers) =
            self.build_signed_request("DELETE", Some(object_key), &[], None, None, now_secs)?;
        let _ = self
            .execute_curl("DELETE", &url, &headers, None, 20)
            .await?;
        Ok(())
    }

    /// Uploads a verified `UMHENCB1` archive to Cloudflare R2 and prunes expired backups
    /// by both aggregate byte ceiling (`max_total_bytes`) and rolling count (`retention_count`).
    ///
    /// # Errors
    /// Returns `UMHError::Crypto` if `encrypted_bytes` lacks the `UMHENCB1` magic header or exceeds
    /// the Free-Tier ceiling, or `UMHError::StorageIo` on network/S3 failures.
    pub async fn upload_encrypted_backup_and_prune(
        &self,
        filename: &str,
        encrypted_bytes: &[u8],
    ) -> Result<R2BackupPushReport, UMHError> {
        if encrypted_bytes.is_empty() || !is_encrypted_backup_archive(encrypted_bytes) {
            return Err(UMHError::Crypto(
                "Refusing R2 upload: backup archive must carry a valid UMHENCB1 encrypted header"
                    .to_string(),
            ));
        }

        let new_size = encrypted_bytes.len() as u64;
        if new_size > self.config.max_total_bytes {
            return Err(UMHError::Crypto(format!(
                "Encrypted backup size ({new_size} bytes) exceeds R2 backup quota ceiling ({} bytes)",
                self.config.max_total_bytes
            )));
        }

        let clean_name = sanitize_backup_filename(filename)?;
        let object_key = format!("{}{}", self.config.prefix, clean_name);

        let mut existing = self.list_backups().await?;
        existing.retain(|obj| obj.key != object_key);

        let mut pruned_keys = Vec::new();
        let mut current_total: u64 = existing.iter().map(|o| o.size_bytes).sum();

        // Pre-prune oldest backups whenever adding the new snapshot would breach the Free Tier cap.
        while current_total.saturating_add(new_size) > self.config.max_total_bytes {
            let Some(oldest) = existing.pop() else {
                break;
            };
            self.delete_backup_object(&oldest.key).await?;
            current_total = current_total.saturating_sub(oldest.size_bytes);
            pruned_keys.push(oldest.key);
        }

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let (put_url, put_headers) = self.build_signed_request(
            "PUT",
            Some(&object_key),
            &[],
            Some(encrypted_bytes),
            Some("application/octet-stream"),
            now_secs,
        )?;
        let _ = self
            .execute_curl("PUT", &put_url, &put_headers, Some(encrypted_bytes), 120)
            .await?;

        // Re-list after PUT so retention pruning reflects true bucket state across restarts.
        let mut after_list = self.list_backups().await?;
        if !after_list.iter().any(|o| o.key == object_key) {
            after_list.insert(
                0,
                R2BackupObject {
                    key: object_key.clone(),
                    size_bytes: new_size,
                    last_modified: format_amz_utc(now_secs).1,
                },
            );
        }

        while after_list.len() > self.config.retention_count {
            let Some(oldest) = after_list.pop() else {
                break;
            };
            if oldest.key == object_key {
                continue;
            }
            self.delete_backup_object(&oldest.key).await?;
            pruned_keys.push(oldest.key);
        }

        let total_backup_bytes: u64 = after_list.iter().map(|o| o.size_bytes).sum();
        Ok(R2BackupPushReport {
            bucket: self.config.bucket.clone(),
            object_key,
            uploaded_bytes: new_size,
            pruned_keys,
            retained_count: after_list.len(),
            total_backup_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{encrypt_backup_bundle, BackupKdfParams};
    use std::sync::Arc;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        sync::Mutex,
    };

    #[test]
    fn rejects_plaintext_or_oversized_archives() {
        let cfg = R2BackupConfig {
            endpoint: "http://127.0.0.1:9".to_string(),
            bucket: "umh-backups".to_string(),
            region: "auto".to_string(),
            access_key_id: "AKIAEXAMPLE".to_string(),
            secret_access_key: "SECRETEXAMPLE".to_string(),
            prefix: "backups/".to_string(),
            retention_count: 2,
            max_total_bytes: 256,
        };
        let client = R2BackupClient::new(cfg);

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");

        let plaintext_err = rt
            .block_on(client.upload_encrypted_backup_and_prune(
                "umh_backup_1.umh-backup.enc",
                b"UMHBACK1_UNENCRYPTED_PLAINTEXT",
            ))
            .expect_err("must reject unencrypted UMHBACK1 payload");
        assert!(plaintext_err.to_string().contains("UMHENCB1"));

        let oversized_payload = encrypt_backup_bundle(
            "secret-passphrase",
            &[0x42u8; 512],
            BackupKdfParams {
                m_cost_kib: 4096,
                t_cost: 1,
                p_cost: 1,
            },
        )
        .expect("encrypt");
        let quota_err = rt
            .block_on(client.upload_encrypted_backup_and_prune(
                "umh_backup_big.umh-backup.enc",
                &oversized_payload,
            ))
            .expect_err("must reject snapshot larger than R2 backup ceiling");
        assert!(quota_err.to_string().contains("quota ceiling"));
    }

    #[test]
    fn parses_list_objects_xml_filtering_to_backups_newest_first() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <ListBucketResult>
            <Contents>
                <Key>posters/mov-1/poster.jpg</Key>
                <LastModified>2026-12-12T10:00:00.000Z</LastModified>
                <Size>9999</Size>
            </Contents>
            <Contents>
                <Key>backups/umh_backup_1000.umh-backup.enc</Key>
                <LastModified>2026-12-10T01:00:00.000Z</LastModified>
                <Size>120</Size>
            </Contents>
            <Contents>
                <Key>backups/umh_backup_2000.umh-backup.enc</Key>
                <LastModified>2026-12-12T01:00:00.000Z</LastModified>
                <Size>240</Size>
            </Contents>
        </ListBucketResult>"#;

        let list = parse_list_objects_v2_backups(xml, "backups/");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].key, "backups/umh_backup_2000.umh-backup.enc");
        assert_eq!(list[1].key, "backups/umh_backup_1000.umh-backup.enc");
    }

    type MockS3Store = Arc<Mutex<BTreeMap<String, (Vec<u8>, String)>>>;

    async fn spawn_mock_s3_server() -> (String, MockS3Store) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock S3 listener");
        let addr = listener.local_addr().expect("local addr");
        let store: MockS3Store = Arc::new(Mutex::new(BTreeMap::new()));
        let store_bg = Arc::clone(&store);

        tokio::spawn(async move {
            let mut seq: u64 = 1;
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let store_req = Arc::clone(&store_bg);
                let req_seq = seq;
                seq += 1;
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let header_end;
                    loop {
                        let Ok(n) = stream.read(&mut chunk).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = pos + 4;
                            break;
                        }
                    }

                    let hdr_text = String::from_utf8_lossy(&buf[..header_end]).to_string();
                    let content_length = hdr_text
                        .lines()
                        .find_map(|line| {
                            let (k, v) = line.split_once(':')?;
                            if k.trim().eq_ignore_ascii_case("content-length") {
                                v.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0);
                    while buf.len() < header_end + content_length {
                        let Ok(n) = stream.read(&mut chunk).await else {
                            break;
                        };
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                    }

                    let request_line = hdr_text.lines().next().unwrap_or("");
                    let mut parts = request_line.split_whitespace();
                    let method = parts.next().unwrap_or("");
                    let target = parts.next().unwrap_or("");
                    let path_only = target.split('?').next().unwrap_or("");

                    assert!(
                        hdr_text.contains("AWS4-HMAC-SHA256 Credential=AKIAEXAMPLE/"),
                        "missing SigV4 authorization header: {hdr_text}"
                    );

                    match method {
                        "GET" => {
                            let map = store_req.lock().await;
                            let mut contents = String::new();
                            for (key, (bytes, modified)) in map.iter() {
                                contents.push_str(&format!(
                                    "<Contents><Key>{key}</Key><LastModified>{modified}</LastModified><Size>{}</Size></Contents>",
                                    bytes.len()
                                ));
                            }
                            let body = format!(
                                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ListBucketResult>{contents}</ListBucketResult>"
                            );
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\n\r\n{}",
                                body.len(),
                                body
                            );
                            let _ = stream.write_all(resp.as_bytes()).await;
                        }
                        "PUT" => {
                            let key = path_only.trim_start_matches("/umh-backups/").to_string();
                            let body = buf[header_end..header_end + content_length].to_vec();
                            let modified = format!("2026-12-12T00:00:{req_seq:02}.000Z");
                            store_req.lock().await.insert(key, (body, modified));
                            let _ = stream
                                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                                .await;
                        }
                        "DELETE" => {
                            let key = path_only.trim_start_matches("/umh-backups/");
                            store_req.lock().await.remove(key);
                            let _ = stream
                                .write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
                                .await;
                        }
                        _ => {
                            let _ = stream
                                .write_all(
                                    b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n",
                                )
                                .await;
                        }
                    }
                });
            }
        });

        (format!("http://{addr}"), store)
    }

    #[tokio::test]
    async fn uploads_encrypted_backups_and_prunes_oldest_beyond_retention() {
        let (endpoint, store) = spawn_mock_s3_server().await;
        let client = R2BackupClient::new(R2BackupConfig {
            endpoint,
            bucket: "umh-backups".to_string(),
            region: "auto".to_string(),
            access_key_id: "AKIAEXAMPLE".to_string(),
            secret_access_key: "SECRETEXAMPLE".to_string(),
            prefix: "backups/".to_string(),
            retention_count: 2,
            max_total_bytes: 1_000_000,
        });

        let params = BackupKdfParams {
            m_cost_kib: 4096,
            t_cost: 1,
            p_cost: 1,
        };
        let b1 = encrypt_backup_bundle("pass", b"UMHBACK1_SNAP_1", params).expect("enc1");
        let b2 = encrypt_backup_bundle("pass", b"UMHBACK1_SNAP_2", params).expect("enc2");
        let b3 = encrypt_backup_bundle("pass", b"UMHBACK1_SNAP_3", params).expect("enc3");

        let r1 = client
            .upload_encrypted_backup_and_prune("umh_backup_1001.umh-backup.enc", &b1)
            .await
            .expect("push 1");
        assert_eq!(r1.retained_count, 1);
        assert!(r1.pruned_keys.is_empty());

        let r2 = client
            .upload_encrypted_backup_and_prune("umh_backup_1002.umh-backup.enc", &b2)
            .await
            .expect("push 2");
        assert_eq!(r2.retained_count, 2);
        assert!(r2.pruned_keys.is_empty());

        let r3 = client
            .upload_encrypted_backup_and_prune("umh_backup_1003.umh-backup.enc", &b3)
            .await
            .expect("push 3");
        assert_eq!(r3.retained_count, 2);
        assert_eq!(
            r3.pruned_keys,
            vec!["backups/umh_backup_1001.umh-backup.enc".to_string()]
        );

        let guard = store.lock().await;
        assert_eq!(guard.len(), 2);
        assert!(!guard.contains_key("backups/umh_backup_1001.umh-backup.enc"));
        assert!(is_encrypted_backup_archive(
            &guard["backups/umh_backup_1003.umh-backup.enc"].0
        ));
    }
}
