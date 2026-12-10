//! Authenticated & Passphrase-Encrypted Disaster Recovery Archive Envelope (`Subphase 7.2.1`).
//!
//! Wraps plaintext `UMHBACK1` disaster recovery bundles in an `Argon2id` + `ChaCha20-Poly1305`
//! AEAD envelope (`UMHENCB1`) so `umh.db`, `identity.seed`, and host configuration are never
//! written or exported unencrypted when stored off-node.

#![forbid(unsafe_code)]

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    ChaCha20Poly1305, Nonce,
};
use rand::RngCore;
use umh_core::error::UMHError;
use zeroize::Zeroizing;

/// 8-byte magic header identifying an Argon2id + ChaCha20-Poly1305 encrypted UMH backup container.
pub const ENCRYPTED_BACKUP_MAGIC: &[u8; 8] = b"UMHENCB1";

/// Format version byte for `UMHENCB1`.
pub const ENCRYPTED_BACKUP_VERSION: u8 = 1;

/// Length of Argon2id salt in bytes.
pub const BACKUP_KDF_SALT_LEN: usize = 16;

/// Length of ChaCha20-Poly1305 nonce in bytes.
pub const BACKUP_AEAD_NONCE_LEN: usize = 12;

/// Fixed unencrypted header size in bytes:
/// `magic[8] + version[1] + m_cost_kib[4] + t_cost[4] + p_cost[4] + salt[16] + nonce[12] = 49`.
pub const ENCRYPTED_BACKUP_HEADER_LEN: usize =
    8 + 1 + 4 + 4 + 4 + BACKUP_KDF_SALT_LEN + BACKUP_AEAD_NONCE_LEN;

/// Default Argon2id memory cost (19 MiB, OWASP balanced minimum) in KiB.
pub const DEFAULT_ARGON2_M_COST_KIB: u32 = 19_456;

/// Default Argon2id iterations count.
pub const DEFAULT_ARGON2_T_COST: u32 = 2;

/// Default Argon2id parallelism factor.
pub const DEFAULT_ARGON2_P_COST: u32 = 1;

/// Explicit KDF work parameters embedded into the authenticated `UMHENCB1` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupKdfParams {
    /// Memory cost in KiB (e.g., `19_456` for 19 MiB).
    pub m_cost_kib: u32,
    /// Time cost (iteration count).
    pub t_cost: u32,
    /// Parallelism factor (lanes).
    pub p_cost: u32,
}

impl Default for BackupKdfParams {
    fn default() -> Self {
        Self {
            m_cost_kib: DEFAULT_ARGON2_M_COST_KIB,
            t_cost: DEFAULT_ARGON2_T_COST,
            p_cost: DEFAULT_ARGON2_P_COST,
        }
    }
}

fn derive_backup_key(
    passphrase: &str,
    salt: &[u8; BACKUP_KDF_SALT_LEN],
    params: BackupKdfParams,
) -> Result<Zeroizing<[u8; 32]>, UMHError> {
    if passphrase.is_empty() {
        return Err(UMHError::Crypto(
            "Backup encryption requires a non-empty passphrase".to_string(),
        ));
    }

    let argon_params = Params::new(params.m_cost_kib, params.t_cost, params.p_cost, Some(32))
        .map_err(|e| UMHError::Crypto(format!("Invalid Argon2id backup parameters: {e}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);

    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut *key)
        .map_err(|e| UMHError::Crypto(format!("Argon2id backup key derivation failed: {e}")))?;

    Ok(key)
}

/// Encrypts a plaintext disaster recovery bundle (`UMHBACK1`) with Argon2id + ChaCha20-Poly1305.
///
/// The unencrypted header is authenticated via Poly1305 AAD so salt, nonce, or KDF parameter
/// tampering is rejected during decryption.
///
/// # Errors
/// Returns `UMHError::Crypto` if the passphrase is empty or `UMHError::Crypto` if KDF/AEAD fails.
pub fn encrypt_backup_bundle(
    passphrase: &str,
    plaintext_bundle: &[u8],
    kdf_params: BackupKdfParams,
) -> Result<Vec<u8>, UMHError> {
    let mut salt = [0u8; BACKUP_KDF_SALT_LEN];
    let mut nonce_bytes = [0u8; BACKUP_AEAD_NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);

    let key = derive_backup_key(passphrase, &salt, kdf_params)?;

    let mut header = Vec::with_capacity(ENCRYPTED_BACKUP_HEADER_LEN);
    header.extend_from_slice(ENCRYPTED_BACKUP_MAGIC);
    header.push(ENCRYPTED_BACKUP_VERSION);
    header.extend_from_slice(&kdf_params.m_cost_kib.to_be_bytes());
    header.extend_from_slice(&kdf_params.t_cost.to_be_bytes());
    header.extend_from_slice(&kdf_params.p_cost.to_be_bytes());
    header.extend_from_slice(&salt);
    header.extend_from_slice(&nonce_bytes);

    let cipher = ChaCha20Poly1305::new((&*key).into());
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext_bundle,
                aad: &header,
            },
        )
        .map_err(|e| UMHError::Crypto(format!("Backup AEAD encryption failed: {e}")))?;

    let mut archive = Vec::with_capacity(header.len() + ciphertext.len());
    archive.extend_from_slice(&header);
    archive.extend_from_slice(&ciphertext);
    Ok(archive)
}

/// Decrypts and authenticates an `UMHENCB1` archive, returning the inner `UMHBACK1` bundle.
///
/// # Errors
/// Returns `UMHError::Crypto` / `UMHError::Crypto` when header magic/version is invalid,
/// the passphrase is wrong, or ciphertext/AAD authentication fails.
pub fn decrypt_backup_bundle(
    passphrase: &str,
    encrypted_archive: &[u8],
) -> Result<Vec<u8>, UMHError> {
    if encrypted_archive.len() < ENCRYPTED_BACKUP_HEADER_LEN + 16 {
        return Err(UMHError::Crypto(
            "Encrypted backup archive is too short or truncated".to_string(),
        ));
    }

    let (header, ciphertext) = encrypted_archive.split_at(ENCRYPTED_BACKUP_HEADER_LEN);
    if &header[..8] != ENCRYPTED_BACKUP_MAGIC {
        return Err(UMHError::Crypto(
            "Invalid encrypted backup magic header (expected UMHENCB1)".to_string(),
        ));
    }
    if header[8] != ENCRYPTED_BACKUP_VERSION {
        return Err(UMHError::Crypto(format!(
            "Unsupported encrypted backup envelope version: {}",
            header[8]
        )));
    }

    let m_cost_kib = u32::from_be_bytes([header[9], header[10], header[11], header[12]]);
    let t_cost = u32::from_be_bytes([header[13], header[14], header[15], header[16]]);
    let p_cost = u32::from_be_bytes([header[17], header[18], header[19], header[20]]);
    if m_cost_kib > 1_048_576 || t_cost > 32 || p_cost > 16 {
        return Err(UMHError::Crypto(
            "Backup KDF parameters exceed safe bounds".to_string(),
        ));
    }

    let mut salt = [0u8; BACKUP_KDF_SALT_LEN];
    salt.copy_from_slice(&header[21..37]);
    let mut nonce_bytes = [0u8; BACKUP_AEAD_NONCE_LEN];
    nonce_bytes.copy_from_slice(&header[37..49]);

    let key = derive_backup_key(
        passphrase,
        &salt,
        BackupKdfParams {
            m_cost_kib,
            t_cost,
            p_cost,
        },
    )?;

    let cipher = ChaCha20Poly1305::new((&*key).into());
    let nonce = Nonce::from_slice(&nonce_bytes);
    cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad: header,
            },
        )
        .map_err(|_| {
            UMHError::Crypto(
                "Encrypted backup authentication failed (wrong passphrase or tampered archive)"
                    .to_string(),
            )
        })
}

/// Checks whether a byte slice begins with the `UMHENCB1` encrypted backup magic header.
#[must_use]
pub fn is_encrypted_backup_archive(bytes: &[u8]) -> bool {
    bytes.len() >= ENCRYPTED_BACKUP_MAGIC.len() && &bytes[..8] == ENCRYPTED_BACKUP_MAGIC
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip_and_tamper_rejection() {
        let payload = b"UMHBACK1_SIMULATED_DATABASE_AND_SEED_SNAPSHOT";
        let params = BackupKdfParams {
            m_cost_kib: 4096,
            t_cost: 1,
            p_cost: 1,
        };
        let enc = encrypt_backup_bundle("correct-horse-battery-staple", payload, params)
            .expect("encryption succeeds");
        assert!(is_encrypted_backup_archive(&enc));
        assert_ne!(&enc[ENCRYPTED_BACKUP_HEADER_LEN..], payload);

        let dec =
            decrypt_backup_bundle("correct-horse-battery-staple", &enc).expect("decrypt succeeds");
        assert_eq!(dec, payload);

        assert!(decrypt_backup_bundle("wrong-passphrase", &enc).is_err());

        let mut tampered_header = enc.clone();
        tampered_header[22] ^= 0x01; // flip bit in salt (authenticated AAD)
        assert!(decrypt_backup_bundle("correct-horse-battery-staple", &tampered_header).is_err());

        let mut tampered_ct = enc;
        let last = tampered_ct.len() - 1;
        tampered_ct[last] ^= 0xFF;
        assert!(decrypt_backup_bundle("correct-horse-battery-staple", &tampered_ct).is_err());
    }
}
