//! Encrypted-at-Rest Cloud Storage Root Credentials (`Subphase 3.2.2`).
//!
//! Encrypts OpenDAL cloud/NAS provider credentials (`CloudflareR2`, `S3`, `BackblazeB2`,
//! `WebDav`, `Sftp`) using a 256-bit `ChaCha20-Poly1305` AEAD key derived via BLAKE3
//! domain separation from the host's long-term identity seed.
//!
//! Binds the authenticated encryption tag (`AAD`) to the canonical `root_id` so encrypted
//! rows stored in SQLite cannot be transplanted across different storage root records.

#![forbid(unsafe_code)]

use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    ChaCha20Poly1305, Nonce,
};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::fmt;
use umh_core::error::UMHError;
use zeroize::{Zeroize, Zeroizing};

/// Prefix identifying an AEAD-encrypted cloud credential envelope persisted in SQLite.
pub const CLOUD_SECRET_ENVELOPE_PREFIX: &str = "UMH_CLOUD_SEC_V1:";

/// BLAKE3 KDF domain-separation context for deriving the cloud-secret encryption key
/// from the host's 32-byte identity seed.
pub const CLOUD_SECRET_KEY_CONTEXT: &str = "umh:storage:cloud-credentials-at-rest-v1";

/// Supported cloud/NAS storage root providers backed by Apache OpenDAL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudProviderKind {
    /// Cloudflare R2 zero-egress object storage (`region = "auto"`).
    CloudflareR2,
    /// Amazon S3 or S3-compatible object storage.
    S3,
    /// Backblaze B2 object storage (native B2 or S3-compatible endpoint).
    BackblazeB2,
    /// Remote WebDAV HTTP/HTTPS share (Nextcloud, Synology, Nginx/Apache DAV).
    WebDav,
    /// Remote SFTP file server.
    Sftp,
}

impl fmt::Display for CloudProviderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CloudflareR2 => write!(f, "cloudflare_r2"),
            Self::S3 => write!(f, "s3"),
            Self::BackblazeB2 => write!(f, "backblaze_b2"),
            Self::WebDav => write!(f, "webdav"),
            Self::Sftp => write!(f, "sftp"),
        }
    }
}

/// Sensitive provider configuration and credentials stored encrypted at rest in SQLite.
///
/// Secrets are zeroized on drop and redacted from all [`fmt::Debug`] formatting.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[zeroize(drop)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum CloudRootCredentials {
    /// Cloudflare R2 bucket credentials (`https://<account_id>.r2.cloudflarestorage.com`).
    CloudflareR2 {
        /// Cloudflare 32-character hex account ID.
        account_id: String,
        /// Target R2 bucket name.
        bucket: String,
        /// R2 S3-compatible access key ID.
        access_key_id: String,
        /// R2 S3-compatible secret access key.
        secret_access_key: String,
        /// Optional custom endpoint override (must be `http://` or `https://` if set).
        endpoint_override: Option<String>,
        /// Virtual root prefix within the bucket (default `"/"`).
        root: String,
    },
    /// Amazon S3 or S3-compatible endpoint credentials.
    S3 {
        /// Target S3 bucket name.
        bucket: String,
        /// AWS or compatible region name (e.g. `"us-east-1"`).
        region: String,
        /// Optional S3-compatible endpoint URL (e.g. MinIO / Wasabi / Garage).
        endpoint: Option<String>,
        /// S3 access key ID.
        access_key_id: String,
        /// S3 secret access key.
        secret_access_key: String,
        /// Prefix inside bucket (default `"/"`).
        root: String,
    },
    /// Backblaze B2 object storage credentials.
    BackblazeB2 {
        /// Target B2 bucket name.
        bucket: String,
        /// Application Key ID (`keyID`).
        application_key_id: String,
        /// Application Key secret (`applicationKey`).
        application_key: String,
        /// Optional native B2 `bucketId` (required if S3 endpoint is omitted).
        bucket_id: Option<String>,
        /// Optional Backblaze B2 S3-compatible endpoint (e.g. `https://s3.us-west-004.backblazeb2.com`).
        endpoint: Option<String>,
        /// Optional region override when using the B2 S3-compatible endpoint.
        region: Option<String>,
        /// Prefix inside bucket (default `"/"`).
        root: String,
    },
    /// Remote WebDAV endpoint credentials.
    WebDav {
        /// Base HTTP/HTTPS WebDAV URL.
        endpoint: String,
        /// Optional Basic/Digest username.
        username: Option<String>,
        /// Optional Basic/Digest password.
        password: Option<String>,
        /// Subdirectory root path inside the DAV share (default `"/"`).
        root: String,
    },
    /// Remote SSH/SFTP endpoint settings.
    Sftp {
        /// SSH/SFTP host and optional port (`host:port`).
        endpoint: String,
        /// Optional SSH username.
        user: Option<String>,
        /// Optional host path to private key file.
        key_path: Option<String>,
        /// Known-hosts verification mode (`Accept` / `Strict` / etc.).
        known_hosts_strategy: Option<String>,
        /// Subdirectory root path on the SFTP server (default `"/"`).
        root: String,
    },
}

impl fmt::Debug for CloudRootCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CloudflareR2 {
                account_id,
                bucket,
                endpoint_override,
                root,
                ..
            } => f
                .debug_struct("CloudflareR2")
                .field("account_id", account_id)
                .field("bucket", bucket)
                .field("endpoint_override", endpoint_override)
                .field("access_key_id", &"[REDACTED]")
                .field("secret_access_key", &"[REDACTED]")
                .field("root", root)
                .finish(),
            Self::S3 {
                bucket,
                region,
                endpoint,
                root,
                ..
            } => f
                .debug_struct("S3")
                .field("bucket", bucket)
                .field("region", region)
                .field("endpoint", endpoint)
                .field("access_key_id", &"[REDACTED]")
                .field("secret_access_key", &"[REDACTED]")
                .field("root", root)
                .finish(),
            Self::BackblazeB2 {
                bucket,
                bucket_id,
                endpoint,
                region,
                root,
                ..
            } => f
                .debug_struct("BackblazeB2")
                .field("bucket", bucket)
                .field("bucket_id", bucket_id)
                .field("endpoint", endpoint)
                .field("region", region)
                .field("application_key_id", &"[REDACTED]")
                .field("application_key", &"[REDACTED]")
                .field("root", root)
                .finish(),
            Self::WebDav { endpoint, root, .. } => f
                .debug_struct("WebDav")
                .field("endpoint", endpoint)
                .field("username", &"[REDACTED]")
                .field("password", &"[REDACTED]")
                .field("root", root)
                .finish(),
            Self::Sftp {
                endpoint,
                user,
                known_hosts_strategy,
                root,
                ..
            } => f
                .debug_struct("Sftp")
                .field("endpoint", endpoint)
                .field("user", user)
                .field("key_path", &"[REDACTED]")
                .field("known_hosts_strategy", known_hosts_strategy)
                .field("root", root)
                .finish(),
        }
    }
}

impl CloudRootCredentials {
    /// Returns the provider classification.
    #[must_use]
    pub fn provider(&self) -> CloudProviderKind {
        match self {
            Self::CloudflareR2 { .. } => CloudProviderKind::CloudflareR2,
            Self::S3 { .. } => CloudProviderKind::S3,
            Self::BackblazeB2 { .. } => CloudProviderKind::BackblazeB2,
            Self::WebDav { .. } => CloudProviderKind::WebDav,
            Self::Sftp { .. } => CloudProviderKind::Sftp,
        }
    }

    /// Returns a non-secret display target string (`r2://<bucket>`, `s3://<bucket>`, or endpoint URL).
    #[must_use]
    pub fn target_summary(&self) -> String {
        match self {
            Self::CloudflareR2 { bucket, .. } => format!("r2://{}", bucket.trim()),
            Self::S3 { bucket, region, .. } => {
                let r = if region.trim().is_empty() {
                    "us-east-1"
                } else {
                    region.trim()
                };
                format!("s3://{} ({r})", bucket.trim())
            }
            Self::BackblazeB2 { bucket, .. } => format!("b2://{}", bucket.trim()),
            Self::WebDav { endpoint, .. } => endpoint.trim().to_string(),
            Self::Sftp { endpoint, .. } => format!("sftp://{}", endpoint.trim()),
        }
    }

    /// Returns the configured virtual root prefix inside the remote bucket or share.
    #[must_use]
    pub fn root_prefix(&self) -> String {
        let raw = match self {
            Self::CloudflareR2 { root, .. }
            | Self::S3 { root, .. }
            | Self::BackblazeB2 { root, .. }
            | Self::WebDav { root, .. }
            | Self::Sftp { root, .. } => root.trim(),
        };
        if raw.is_empty() {
            "/".to_string()
        } else {
            raw.to_string()
        }
    }

    /// Returns a redacted non-secret hint identifying the configured credential without exposing secrets.
    #[must_use]
    pub fn credential_hint(&self) -> String {
        match self {
            Self::CloudflareR2 { access_key_id, .. } | Self::S3 { access_key_id, .. } => {
                format!("key:{}", mask_identifier(access_key_id))
            }
            Self::BackblazeB2 {
                application_key_id, ..
            } => format!("key:{}", mask_identifier(application_key_id)),
            Self::WebDav {
                username, password, ..
            } => {
                let user_part = username
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(mask_identifier)
                    .unwrap_or_else(|| "anonymous".to_string());
                let pw_part = if password.as_deref().is_some_and(|s| !s.is_empty()) {
                    "pwd:set"
                } else {
                    "pwd:none"
                };
                format!("user:{user_part} ({pw_part})")
            }
            Self::Sftp { user, key_path, .. } => {
                let user_part = user.as_deref().map(str::trim).unwrap_or("default");
                let key_part = if key_path.as_deref().is_some_and(|s| !s.is_empty()) {
                    "key:set"
                } else {
                    "key:agent"
                };
                format!("user:{user_part} ({key_part})")
            }
        }
    }

    /// Validates required fields and safe endpoint URL schemes before encryption or probing.
    ///
    /// # Errors
    /// Returns `UMHError::Config` if mandatory credentials or valid `http://`/`https://` endpoints
    /// are missing.
    pub fn validate(&self) -> Result<(), UMHError> {
        match self {
            Self::CloudflareR2 {
                account_id,
                bucket,
                access_key_id,
                secret_access_key,
                endpoint_override,
                ..
            } => {
                if bucket.trim().is_empty()
                    || access_key_id.trim().is_empty()
                    || secret_access_key.trim().is_empty()
                    || (account_id.trim().is_empty()
                        && endpoint_override
                            .as_deref()
                            .is_none_or(|s| s.trim().is_empty()))
                {
                    return Err(UMHError::Config(
                        "Cloudflare R2 requires account_id (or endpoint_override), bucket, access_key_id, and secret_access_key".into(),
                    ));
                }
                if let Some(ep) = endpoint_override
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    validate_http_url(ep, "Cloudflare R2 endpoint_override")?;
                }
            }
            Self::S3 {
                bucket,
                endpoint,
                access_key_id,
                secret_access_key,
                ..
            } => {
                if bucket.trim().is_empty()
                    || access_key_id.trim().is_empty()
                    || secret_access_key.trim().is_empty()
                {
                    return Err(UMHError::Config(
                        "S3 requires bucket, access_key_id, and secret_access_key".into(),
                    ));
                }
                if let Some(ep) = endpoint.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    validate_http_url(ep, "S3 endpoint")?;
                }
            }
            Self::BackblazeB2 {
                bucket,
                application_key_id,
                application_key,
                bucket_id,
                endpoint,
                ..
            } => {
                if bucket.trim().is_empty()
                    || application_key_id.trim().is_empty()
                    || application_key.trim().is_empty()
                {
                    return Err(UMHError::Config(
                        "Backblaze B2 requires bucket, application_key_id, and application_key"
                            .into(),
                    ));
                }
                let has_ep = endpoint
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|ep| validate_http_url(ep, "Backblaze B2 endpoint"))
                    .transpose()?
                    .is_some();
                let has_bucket_id = bucket_id.as_deref().is_some_and(|s| !s.trim().is_empty());
                if !has_ep && !has_bucket_id {
                    return Err(UMHError::Config(
                        "Backblaze B2 requires either an S3-compatible endpoint URL or native bucket_id".into(),
                    ));
                }
            }
            Self::WebDav { endpoint, .. } => {
                let ep = endpoint.trim();
                if ep.is_empty() {
                    return Err(UMHError::Config(
                        "WebDAV requires a non-empty http:// or https:// endpoint URL".into(),
                    ));
                }
                validate_http_url(ep, "WebDAV endpoint")?;
            }
            Self::Sftp { endpoint, .. } => {
                if endpoint.trim().is_empty() {
                    return Err(UMHError::Config(
                        "SFTP requires a non-empty host:port endpoint".into(),
                    ));
                }
            }
        }
        Ok(())
    }
}

fn validate_http_url(raw: &str, label: &str) -> Result<(), UMHError> {
    let lower = raw.trim().to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err(UMHError::Config(format!(
            "{label} must begin with http:// or https://"
        )));
    }
    Ok(())
}

fn mask_identifier(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "unset".to_string();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        return "*".repeat(chars.len());
    }
    let head: String = chars.iter().take(4).collect();
    let tail: String = chars.iter().skip(chars.len() - 4).collect();
    if chars.len() <= 8 {
        format!("{head}****")
    } else {
        format!("{head}****{tail}")
    }
}

/// Derives the 256-bit `ChaCha20-Poly1305` encryption key from the host's 32-byte identity seed.
#[must_use]
pub fn derive_cloud_secrets_key(host_identity_seed: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    Zeroizing::new(crate::hash::derive_key(
        CLOUD_SECRET_KEY_CONTEXT,
        host_identity_seed,
    ))
}

fn build_aad(root_id: &str) -> Vec<u8> {
    format!("umh:cloud-root:v1:{}", root_id.trim()).into_bytes()
}

/// Encrypts [`CloudRootCredentials`] into a compact versioned AEAD envelope (`UMH_CLOUD_SEC_V1:<hex>`).
///
/// # Errors
/// Returns `UMHError::Config` if `root_id` or credential fields are invalid, or `UMHError::Crypto`
/// if encryption fails.
pub fn encrypt_cloud_credentials(
    host_identity_seed: &[u8; 32],
    root_id: &str,
    creds: &CloudRootCredentials,
) -> Result<String, UMHError> {
    if root_id.trim().is_empty() {
        return Err(UMHError::Config(
            "Cannot encrypt cloud credentials without non-empty root_id".into(),
        ));
    }
    creds.validate()?;

    let key = derive_cloud_secrets_key(host_identity_seed);
    let cipher = ChaCha20Poly1305::new_from_slice(&*key)
        .map_err(|e| UMHError::Crypto(format!("Cloud credential cipher init failed: {e}")))?;

    let plaintext = Zeroizing::new(
        serde_json::to_vec(creds)
            .map_err(|e| UMHError::Crypto(format!("Failed serializing cloud credentials: {e}")))?,
    );
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let aad = build_aad(root_id);

    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext.as_slice(),
                aad: &aad,
            },
        )
        .map_err(|e| UMHError::Crypto(format!("Cloud credential encryption failed: {e}")))?;

    let mut combined = Vec::with_capacity(12 + ciphertext.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&ciphertext);

    Ok(format!(
        "{CLOUD_SECRET_ENVELOPE_PREFIX}{}",
        hex::encode(combined)
    ))
}

/// Decrypts an AEAD envelope (`UMH_CLOUD_SEC_V1:<hex>`) using the host's identity seed and `root_id` AAD.
///
/// # Errors
/// Returns `UMHError::Crypto` if the envelope is malformed, tampered with, decrypted under
/// a different host seed, or transplanted from a different `root_id`.
pub fn decrypt_cloud_credentials(
    host_identity_seed: &[u8; 32],
    root_id: &str,
    envelope: &str,
) -> Result<CloudRootCredentials, UMHError> {
    let encoded = envelope
        .trim()
        .strip_prefix(CLOUD_SECRET_ENVELOPE_PREFIX)
        .ok_or_else(|| {
            UMHError::Crypto("Invalid encrypted cloud credential envelope prefix".into())
        })?;
    let raw = hex::decode(encoded)
        .map_err(|e| UMHError::Crypto(format!("Corrupt hex in cloud credential envelope: {e}")))?;
    if raw.len() < 12 + 16 {
        return Err(UMHError::Crypto(
            "Truncated encrypted cloud credential envelope".into(),
        ));
    }

    let (nonce_bytes, ciphertext) = raw.split_at(12);
    let key = derive_cloud_secrets_key(host_identity_seed);
    let cipher = ChaCha20Poly1305::new_from_slice(&*key)
        .map_err(|e| UMHError::Crypto(format!("Cloud credential cipher init failed: {e}")))?;

    let aad = build_aad(root_id);
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                Nonce::from_slice(nonce_bytes),
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| {
                UMHError::Crypto(
                    "Cloud credential authentication failed (wrong host seed or mismatched root ID)"
                        .into(),
                )
            })?,
    );

    serde_json::from_slice(plaintext.as_slice())
        .map_err(|e| UMHError::Crypto(format!("Corrupt decrypted cloud credentials JSON: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_r2_creds() -> CloudRootCredentials {
        CloudRootCredentials::CloudflareR2 {
            account_id: "897778b27e2a5f47f3a13f79082ae68d".to_string(),
            bucket: "umh-cinema-archive".to_string(),
            access_key_id: "AKIAEXAMPLEKEY1234".to_string(),
            secret_access_key: "super-secret-r2-token-value-xyz".to_string(),
            endpoint_override: None,
            root: "/movies".to_string(),
        }
    }

    #[test]
    fn encrypt_decrypt_roundtrip_with_host_seed() {
        let seed = [0x42_u8; 32];
        let creds = sample_r2_creds();

        let envelope =
            encrypt_cloud_credentials(&seed, "root_cloud_r2_01", &creds).expect("encrypt ok");
        assert!(envelope.starts_with(CLOUD_SECRET_ENVELOPE_PREFIX));
        assert!(!envelope.contains("super-secret-r2-token-value-xyz"));
        assert!(!envelope.contains("AKIAEXAMPLEKEY1234"));

        let decrypted =
            decrypt_cloud_credentials(&seed, "root_cloud_r2_01", &envelope).expect("decrypt ok");
        assert_eq!(decrypted, creds);
    }

    #[test]
    fn wrong_host_seed_fails_decryption() {
        let seed_a = [0x11_u8; 32];
        let seed_b = [0x22_u8; 32];
        let creds = sample_r2_creds();

        let envelope =
            encrypt_cloud_credentials(&seed_a, "root_cloud_r2_01", &creds).expect("encrypt");
        assert!(matches!(
            decrypt_cloud_credentials(&seed_b, "root_cloud_r2_01", &envelope),
            Err(UMHError::Crypto(_))
        ));
    }

    #[test]
    fn swapped_root_id_aad_fails_authentication() {
        let seed = [0x77_u8; 32];
        let creds = sample_r2_creds();

        let envelope =
            encrypt_cloud_credentials(&seed, "root_cloud_r2_01", &creds).expect("encrypt");
        assert!(matches!(
            decrypt_cloud_credentials(&seed, "root_cloud_r2_02", &envelope),
            Err(UMHError::Crypto(_))
        ));
    }

    #[test]
    fn debug_and_hint_redact_secrets() {
        let creds = sample_r2_creds();
        let debug_str = format!("{creds:?}");
        assert!(!debug_str.contains("super-secret-r2-token-value-xyz"));
        assert!(!debug_str.contains("AKIAEXAMPLEKEY1234"));
        assert!(debug_str.contains("[REDACTED]"));

        let hint = creds.credential_hint();
        assert_eq!(hint, "key:AKIA****1234");
        assert!(!hint.contains("super-secret"));
    }
}
