//! Cloudflare R2 (S3-compatible) Free-Tier Thumbnail, Poster & Trickplay Asset Mirror (`Subphase 2.2.1`).
//!
//! Offloads bounded generated artwork (`<= 16 MiB` per object, capped under `9.5 GB` aggregate to stay
//! safely within Cloudflare R2's 10 GB / `$0` egress Free Tier) using pure-Rust `#![forbid(unsafe_code)]`
//! AWS Signature V4 (`AWS4-HMAC-SHA256`) signing for `PUT` uploads and signed presigned `GET` / public CDN URLs.
//! Bulk raw video/audio media streams NEVER touch R2.

use crate::error::{MediaError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Hard Cloudflare R2 Free-Tier storage guard ceiling (9.5 GB < 10 GB Free Tier allowance).
pub const DEFAULT_R2_MAX_TOTAL_BYTES: u64 = 9_500_000_000;

/// Hard ceiling per mirrored image/trickplay object (16 MiB) preventing raw video upload into R2.
pub const DEFAULT_R2_MAX_ASSET_BYTES: usize = 16 * 1024 * 1024;

/// Default presigned GET URL validity duration (1 hour).
pub const DEFAULT_R2_PRESIGN_TTL_SECS: u64 = 3600;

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

/// Computes the RFC 6234 SHA-256 digest of `data`.
#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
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
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let (chunks, _) = padded.as_chunks::<64>();
    for block in chunks {
        let mut w = [0u32; 64];
        let (words, _) = block.as_chunks::<4>();
        for (i, word) in words.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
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

/// Computes RFC 2104 HMAC-SHA256.
#[must_use]
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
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

/// Lowercase hexadecimal encoding without extra crate dependency.
#[must_use]
pub fn hex_lower(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 0x0f) as usize] as char);
    }
    out
}

fn percent_encode_component(raw: &str, encode_slash: bool) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if is_unreserved || (!encode_slash && b == b'/') {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) & 0x0f;
            let lo = b & 0x0f;
            out.push(
                char::from_digit(u32::from(hi), 16)
                    .unwrap_or('0')
                    .to_ascii_uppercase(),
            );
            out.push(
                char::from_digit(u32::from(lo), 16)
                    .unwrap_or('0')
                    .to_ascii_uppercase(),
            );
        }
    }
    out
}

/// Converts UNIX epoch seconds to `(YYYYMMDD, YYYYMMDDTHHMMSSZ)` in UTC.
#[must_use]
pub fn format_amz_utc(unix_secs: u64) -> (String, String) {
    let secs_of_day = unix_secs % 86_400;
    let days = (unix_secs / 86_400) as i64;
    // Civil date from Unix day count (Howard Hinnant algorithm)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);

    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    let date_stamp = format!("{year:04}{m:02}{d:02}");
    let amz_date = format!("{date_stamp}T{hour:02}{minute:02}{second:02}Z");
    (date_stamp, amz_date)
}

/// Logical asset classes mirrored into Cloudflare R2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum R2AssetKind {
    /// Movie or series poster/backdrop artwork.
    Poster {
        /// Media catalog identifier.
        media_id: String,
        /// Artwork kind (`poster` or `backdrop`).
        kind: String,
        /// Normalized extension (`jpg`, `webp`, `png`).
        ext: String,
    },
    /// Photo WebP thumbnail (`320` or `1080`).
    PhotoThumb {
        /// Photo identifier.
        photo_id: String,
        /// Target pixel size bucket.
        size_px: u32,
    },
    /// Video item extracted JPEG thumbnail.
    MediaThumb {
        /// Media catalog identifier.
        media_id: String,
    },
    /// Timeline trickplay JPEG preview frame for quantized second bucket.
    TrickplayFrame {
        /// Media catalog identifier.
        media_id: String,
        /// Quantized timeline offset in seconds.
        bucket_secs: u64,
    },
    /// WebVTT trickplay cue sheet.
    TrickplayCues {
        /// Media catalog identifier.
        media_id: String,
    },
}

fn sanitize_key_segment(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl R2AssetKind {
    /// Canonical R2 object key path (`no leading slash`).
    #[must_use]
    pub fn object_key(&self) -> String {
        match self {
            Self::Poster {
                media_id,
                kind,
                ext,
            } => {
                let id = sanitize_key_segment(media_id);
                let kind_clean = if kind.eq_ignore_ascii_case("backdrop") {
                    "backdrop"
                } else {
                    "poster"
                };
                let ext_clean = sanitize_key_segment(ext).to_ascii_lowercase();
                let final_ext = if ext_clean.is_empty() {
                    "jpg".to_string()
                } else {
                    ext_clean
                };
                format!("posters/{id}/{kind_clean}.{final_ext}")
            }
            Self::PhotoThumb { photo_id, size_px } => {
                let id = sanitize_key_segment(photo_id);
                let bucket = if *size_px >= 720 { 1080 } else { 320 };
                format!("thumbs/photos/{id}_{bucket}.webp")
            }
            Self::MediaThumb { media_id } => {
                let id = sanitize_key_segment(media_id);
                format!("thumbs/media/{id}.jpg")
            }
            Self::TrickplayFrame {
                media_id,
                bucket_secs,
            } => {
                let id = sanitize_key_segment(media_id);
                format!("trickplay/{id}/{bucket_secs}.jpg")
            }
            Self::TrickplayCues { media_id } => {
                let id = sanitize_key_segment(media_id);
                format!("trickplay/{id}/cues.vtt")
            }
        }
    }
}

/// Configuration for Cloudflare R2 S3-compatible asset mirroring.
#[derive(Debug, Clone)]
pub struct R2CacheConfig {
    /// S3 API endpoint URL (e.g. `https://<account_id>.r2.cloudflarestorage.com`).
    pub endpoint: String,
    /// R2 bucket name.
    pub bucket: String,
    /// AWS SigV4 region (`"auto"` for Cloudflare R2).
    pub region: String,
    /// R2 S3 access key ID.
    pub access_key_id: String,
    /// R2 S3 secret access key.
    pub secret_access_key: String,
    /// Optional public CDN domain (`https://cdn.yourdomain.com` or `https://pub-xxx.r2.dev`).
    pub public_base_url: Option<String>,
    /// Presigned URL expiration lifetime in seconds when `public_base_url` is absent.
    pub presign_ttl_secs: u64,
    /// Aggregate byte ceiling (`<= 9.5 GB` R2 Free Tier guard).
    pub max_total_bytes: u64,
    /// Max single-object upload size (`<= 16 MiB`).
    pub max_asset_bytes: usize,
}

impl R2CacheConfig {
    /// Loads opt-in R2 asset mirror config from `UMH_R2_*` environment variables.
    ///
    /// Returns `None` unless `UMH_R2_BUCKET`, `UMH_R2_ACCESS_KEY_ID`, `UMH_R2_SECRET_ACCESS_KEY`,
    /// and either `UMH_R2_ENDPOINT` or `UMH_R2_ACCOUNT_ID` are provided.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let bucket = std::env::var("UMH_R2_BUCKET")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())?;
        let access_key_id = std::env::var("UMH_R2_ACCESS_KEY_ID")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())?;
        let secret_access_key = std::env::var("UMH_R2_SECRET_ACCESS_KEY")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())?;

        let endpoint = std::env::var("UMH_R2_ENDPOINT")
            .ok()
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty())
            .or_else(|| {
                std::env::var("UMH_R2_ACCOUNT_ID")
                    .ok()
                    .map(|id| id.trim().to_string())
                    .filter(|id| !id.is_empty())
                    .map(|id| format!("https://{id}.r2.cloudflarestorage.com"))
            })?;

        let region = std::env::var("UMH_R2_REGION")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "auto".to_string());

        let public_base_url = std::env::var("UMH_R2_PUBLIC_BASE_URL")
            .ok()
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| v.starts_with("https://") || v.starts_with("http://"));

        let presign_ttl_secs = std::env::var("UMH_R2_PRESIGN_TTL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(DEFAULT_R2_PRESIGN_TTL_SECS)
            .clamp(60, 86_400);

        let max_total_bytes = std::env::var("UMH_R2_MAX_BYTES")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(DEFAULT_R2_MAX_TOTAL_BYTES)
            .min(DEFAULT_R2_MAX_TOTAL_BYTES);

        Some(Self {
            endpoint,
            bucket,
            region,
            access_key_id,
            secret_access_key,
            public_base_url,
            presign_ttl_secs,
            max_total_bytes,
            max_asset_bytes: DEFAULT_R2_MAX_ASSET_BYTES,
        })
    }

    fn endpoint_scheme_and_host(&self) -> Result<(&str, &str)> {
        let trimmed = self.endpoint.trim_end_matches('/');
        let (scheme, rest) = trimmed.split_once("://").ok_or_else(|| {
            MediaError::InvalidMetadata("UMH_R2_ENDPOINT must include http:// or https://".into())
        })?;
        let host = rest.split('/').next().unwrap_or("");
        if host.is_empty() {
            return Err(MediaError::InvalidMetadata(
                "Invalid UMH_R2_ENDPOINT host".into(),
            ));
        }
        Ok((scheme, host))
    }
}

/// Snapshot of Cloudflare R2 asset mirror telemetry (`GET /api/v1/media/r2/status`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct R2MirrorStatus {
    /// Whether R2 asset mirroring is enabled.
    pub enabled: bool,
    /// Target R2 bucket name.
    pub bucket: Option<String>,
    /// Optional public CDN base URL.
    pub public_base_url: Option<String>,
    /// Tracked mirrored bytes in this host lifecycle.
    pub used_bytes: u64,
    /// Configured R2 quota ceiling in bytes (`<= 9.5 GB`).
    pub max_total_bytes: u64,
    /// Number of tracked mirrored objects.
    pub mirrored_objects: usize,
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

/// S3-compatible Cloudflare R2 artwork/thumbnail/trickplay cache mirror.
#[derive(Clone)]
pub struct R2AssetMirror {
    config: R2CacheConfig,
    ledger: Arc<RwLock<HashMap<String, u64>>>,
}

impl R2AssetMirror {
    /// Constructs a new mirror instance with explicit configuration.
    #[must_use]
    pub fn new(config: R2CacheConfig) -> Self {
        Self {
            config,
            ledger: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Global singleton initialized lazily from `UMH_R2_*` environment variables.
    #[must_use]
    pub fn global() -> Option<&'static Self> {
        static GLOBAL: OnceLock<Option<R2AssetMirror>> = OnceLock::new();
        GLOBAL
            .get_or_init(|| R2CacheConfig::from_env().map(R2AssetMirror::new))
            .as_ref()
    }

    /// Returns current R2 mirror telemetry and quota state.
    #[must_use]
    pub fn status(&self) -> R2MirrorStatus {
        let guard = self.ledger.read().unwrap_or_else(|p| p.into_inner());
        let used_bytes: u64 = guard.values().copied().sum();
        R2MirrorStatus {
            enabled: true,
            bucket: Some(self.config.bucket.clone()),
            public_base_url: self.config.public_base_url.clone(),
            used_bytes,
            max_total_bytes: self.config.max_total_bytes,
            mirrored_objects: guard.len(),
        }
    }

    /// Returns true if `object_key` was mirrored in the active session.
    #[must_use]
    pub fn is_mirrored(&self, object_key: &str) -> bool {
        self.ledger
            .read()
            .map(|g| g.contains_key(object_key))
            .unwrap_or(false)
    }

    /// Resolves either the public CDN URL or a SigV4 presigned `GET` URL for `object_key`.
    ///
    /// # Errors
    /// Returns `MediaError::InvalidMetadata` if endpoint URL parsing fails.
    pub fn resolve_asset_url(&self, object_key: &str, unix_secs: u64) -> Result<String> {
        let clean_key = object_key.trim_start_matches('/');
        if let Some(ref public_base) = self.config.public_base_url {
            return Ok(format!(
                "{}/{}",
                public_base.trim_end_matches('/'),
                percent_encode_component(clean_key, false)
            ));
        }
        self.presign_get_url(clean_key, unix_secs, self.config.presign_ttl_secs)
    }

    /// Generates an AWS Signature V4 presigned S3/R2 `GET` URL.
    ///
    /// # Errors
    /// Returns `MediaError::InvalidMetadata` if endpoint URL parsing fails.
    pub fn presign_get_url(
        &self,
        object_key: &str,
        unix_secs: u64,
        ttl_secs: u64,
    ) -> Result<String> {
        let (scheme, host) = self.config.endpoint_scheme_and_host()?;
        let clean_key = object_key.trim_start_matches('/');
        let encoded_uri = format!(
            "/{}/{}",
            percent_encode_component(&self.config.bucket, true),
            percent_encode_component(clean_key, false)
        );
        let (date_stamp, amz_date) = format_amz_utc(unix_secs);
        let scope = format!("{date_stamp}/{}/s3/aws4_request", self.config.region);
        let expires = ttl_secs.clamp(60, 86_400);
        let credential = format!("{}/{scope}", self.config.access_key_id);

        let canonical_query = [
            ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_string()),
            (
                "X-Amz-Credential",
                percent_encode_component(&credential, true),
            ),
            ("X-Amz-Date", amz_date.clone()),
            ("X-Amz-Expires", expires.to_string()),
            ("X-Amz-SignedHeaders", "host".to_string()),
        ]
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");

        let canonical_headers = format!("host:{host}\n");
        let canonical_request = format!(
            "GET\n{encoded_uri}\n{canonical_query}\n{canonical_headers}\nhost\nUNSIGNED-PAYLOAD"
        );
        let canonical_hash = hex_lower(&sha256(canonical_request.as_bytes()));
        let string_to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{canonical_hash}");
        let signing_key = derive_sigv4_signing_key(
            &self.config.secret_access_key,
            &date_stamp,
            &self.config.region,
            "s3",
        );
        let signature = hex_lower(&hmac_sha256(&signing_key, string_to_sign.as_bytes()));

        Ok(format!(
            "{scheme}://{host}{encoded_uri}?{canonical_query}&X-Amz-Signature={signature}"
        ))
    }

    /// Computes AWS SigV4 authorization headers and full URL for an S3/R2 `PUT` request.
    ///
    /// # Errors
    /// Returns `MediaError::InvalidMetadata` if endpoint URL parsing fails.
    pub fn build_signed_put_request(
        &self,
        object_key: &str,
        payload: &[u8],
        content_type: &str,
        unix_secs: u64,
    ) -> Result<(String, Vec<(&'static str, String)>)> {
        let (scheme, host) = self.config.endpoint_scheme_and_host()?;
        let clean_key = object_key.trim_start_matches('/');
        let encoded_uri = format!(
            "/{}/{}",
            percent_encode_component(&self.config.bucket, true),
            percent_encode_component(clean_key, false)
        );
        let (date_stamp, amz_date) = format_amz_utc(unix_secs);
        let payload_hash = hex_lower(&sha256(payload));
        let scope = format!("{date_stamp}/{}/s3/aws4_request", self.config.region);

        let canonical_headers = format!(
            "content-type:{content_type}\nhost:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let signed_headers = "content-type;host;x-amz-content-sha256;x-amz-date";
        let canonical_request =
            format!("PUT\n{encoded_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}");
        let canonical_hash = hex_lower(&sha256(canonical_request.as_bytes()));
        let string_to_sign = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{canonical_hash}");
        let signing_key = derive_sigv4_signing_key(
            &self.config.secret_access_key,
            &date_stamp,
            &self.config.region,
            "s3",
        );
        let signature = hex_lower(&hmac_sha256(&signing_key, string_to_sign.as_bytes()));

        let auth_header = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.config.access_key_id
        );

        let headers = vec![
            ("Content-Type", content_type.to_string()),
            (
                "Cache-Control",
                "public, max-age=604800, immutable".to_string(),
            ),
            ("x-amz-content-sha256", payload_hash),
            ("x-amz-date", amz_date),
            ("Authorization", auth_header),
        ];

        Ok((format!("{scheme}://{host}{encoded_uri}"), headers))
    }

    /// Uploads a bounded poster, thumbnail, or trickplay object to Cloudflare R2 and returns its CDN/presigned URL.
    ///
    /// Enforces `<= max_asset_bytes` (16 MiB) and `< max_total_bytes` (9.5 GB) Free-Tier caps.
    ///
    /// # Errors
    /// Returns `MediaError::InvalidMetadata` or `MediaError::Io` on quota overflow, invalid endpoint, timeout, or upload failure.
    pub async fn mirror_bytes(
        &self,
        asset: &R2AssetKind,
        payload: &[u8],
        content_type: &str,
    ) -> Result<String> {
        if payload.is_empty() {
            return Err(MediaError::InvalidMetadata(
                "Cannot mirror empty R2 asset".into(),
            ));
        }
        if payload.len() > self.config.max_asset_bytes {
            return Err(MediaError::InvalidMetadata(format!(
                "Asset size {} exceeds R2 per-object cap ({} bytes)",
                payload.len(),
                self.config.max_asset_bytes
            )));
        }

        let key = asset.object_key();
        let new_size = payload.len() as u64;
        {
            let guard = self.ledger.read().unwrap_or_else(|p| p.into_inner());
            let prev = guard.get(&key).copied().unwrap_or(0);
            let total: u64 = guard.values().copied().sum();
            let projected = total.saturating_sub(prev).saturating_add(new_size);
            if projected > self.config.max_total_bytes {
                return Err(MediaError::InvalidMetadata(format!(
                    "R2 Free-Tier quota ceiling reached ({projected} > {} bytes)",
                    self.config.max_total_bytes
                )));
            }
        }

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let (put_url, headers) =
            self.build_signed_put_request(&key, payload, content_type, now_secs)?;

        let mut cmd = Command::new("curl");
        cmd.arg("-fsS")
            .arg("-X")
            .arg("PUT")
            .arg("--max-time")
            .arg("12")
            .arg("--data-binary")
            .arg("@-");
        for (h_name, h_val) in &headers {
            cmd.arg("-H").arg(format!("{h_name}: {h_val}"));
        }
        cmd.arg(&put_url)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| MediaError::Io(format!("Failed spawning curl for R2 PUT: {e}")))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(payload)
                .await
                .map_err(|e| MediaError::Io(format!("Failed streaming asset to curl: {e}")))?;
            let _ = stdin.shutdown().await;
        }

        let output = tokio::time::timeout(Duration::from_secs(14), child.wait_with_output())
            .await
            .map_err(|_| MediaError::Io("R2 PUT upload timed out".into()))?
            .map_err(|e| MediaError::Io(format!("R2 PUT upload failed: {e}")))?;

        if !output.status.success() {
            let err_msg = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(MediaError::Io(format!(
                "R2 PUT returned {}: {err_msg}",
                output.status
            )));
        }

        if let Ok(mut guard) = self.ledger.write() {
            guard.insert(key.clone(), new_size);
        }

        self.resolve_asset_url(&key, now_secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn sample_config(endpoint: String, public_base_url: Option<String>) -> R2CacheConfig {
        R2CacheConfig {
            endpoint,
            bucket: "umh-edge-cache".to_string(),
            region: "auto".to_string(),
            access_key_id: "AKIAIOSFODNN7EXAMPLE".to_string(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string(),
            public_base_url,
            presign_ttl_secs: 3600,
            max_total_bytes: DEFAULT_R2_MAX_TOTAL_BYTES,
            max_asset_bytes: DEFAULT_R2_MAX_ASSET_BYTES,
        }
    }

    #[test]
    fn sha256_and_hmac_match_standard_reference_vectors() {
        // NIST SHA-256 vector for "abc"
        assert_eq!(
            hex_lower(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // RFC 4231 Test Case 2
        assert_eq!(
            hex_lower(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // UTC timestamp formatting
        assert_eq!(
            format_amz_utc(1_700_000_000),
            ("20231114".to_string(), "20231114T221320Z".to_string())
        );
    }

    #[test]
    fn generates_canonical_keys_presigned_urls_and_cdn_urls() {
        let poster = R2AssetKind::Poster {
            media_id: "mov/123".to_string(),
            kind: "poster".to_string(),
            ext: "jpg".to_string(),
        };
        let thumb = R2AssetKind::PhotoThumb {
            photo_id: "ph-99".to_string(),
            size_px: 1080,
        };
        let trick = R2AssetKind::TrickplayFrame {
            media_id: "mov_1".to_string(),
            bucket_secs: 20,
        };
        assert_eq!(poster.object_key(), "posters/mov_123/poster.jpg");
        assert_eq!(thumb.object_key(), "thumbs/photos/ph-99_1080.webp");
        assert_eq!(trick.object_key(), "trickplay/mov_1/20.jpg");

        let private_mirror = R2AssetMirror::new(sample_config(
            "https://acc123.r2.cloudflarestorage.com".to_string(),
            None,
        ));
        let signed = private_mirror
            .resolve_asset_url(&poster.object_key(), 1_700_000_000)
            .unwrap();
        assert!(signed.starts_with(
            "https://acc123.r2.cloudflarestorage.com/umh-edge-cache/posters/mov_123/poster.jpg?"
        ));
        assert!(signed.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"));
        assert!(signed.contains(
            "X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20231114%2Fauto%2Fs3%2Faws4_request"
        ));
        assert!(signed.contains("X-Amz-Signature="));

        let cdn_mirror = R2AssetMirror::new(sample_config(
            "https://acc123.r2.cloudflarestorage.com".to_string(),
            Some("https://cdn.example.com".to_string()),
        ));
        let cdn_url = cdn_mirror
            .resolve_asset_url(&poster.object_key(), 1_700_000_000)
            .unwrap();
        assert_eq!(
            cdn_url,
            "https://cdn.example.com/posters/mov_123/poster.jpg"
        );
    }

    #[tokio::test]
    async fn enforces_r2_quota_limits_and_performs_signed_put_upload() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let resp = "HTTP/1.1 200 OK\r\nETag: \"abc123\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            socket.write_all(resp.as_bytes()).await.unwrap();
            req
        });

        let mut cfg = sample_config(
            format!("http://{addr}"),
            Some("https://cdn.umh.dev".to_string()),
        );
        cfg.max_total_bytes = 256;
        cfg.max_asset_bytes = 128;
        let mirror = R2AssetMirror::new(cfg);

        // Oversized single asset (> 128 bytes) rejected before network I/O
        let too_big = vec![0xAAu8; 200];
        let err = mirror
            .mirror_bytes(
                &R2AssetKind::MediaThumb {
                    media_id: "mov_big".to_string(),
                },
                &too_big,
                "image/jpeg",
            )
            .await
            .unwrap_err();
        assert!(err.to_string().contains("exceeds R2 per-object cap"));

        // Bounded thumbnail succeeds and signs AWS4-HMAC-SHA256 PUT
        let sample_jpg = b"FAKE_JPEG_THUMB_BYTES_12345";
        let cdn_url = mirror
            .mirror_bytes(
                &R2AssetKind::MediaThumb {
                    media_id: "mov_ok".to_string(),
                },
                sample_jpg,
                "image/jpeg",
            )
            .await
            .unwrap();
        assert_eq!(cdn_url, "https://cdn.umh.dev/thumbs/media/mov_ok.jpg");
        assert!(mirror.is_mirrored("thumbs/media/mov_ok.jpg"));
        assert_eq!(mirror.status().used_bytes, sample_jpg.len() as u64);

        let captured = server.await.unwrap();
        assert!(captured.starts_with("PUT /umh-edge-cache/thumbs/media/mov_ok.jpg HTTP/"));
        assert!(captured.contains("Authorization: AWS4-HMAC-SHA256 Credential="));
    }
}
