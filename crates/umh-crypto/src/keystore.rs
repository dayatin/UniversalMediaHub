//! Secure device identity keystore abstraction and implementations.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-IAM-004`, `FR-CLI-006`, `NFR-SEC-002`).

#![forbid(unsafe_code)]

use async_trait::async_trait;
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Nonce,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use umh_core::error::UMHError;
use zeroize::{Zeroize, Zeroizing};

use crate::identity::{DeviceIdentityKeypair, DevicePublicIdentity};

/// Magic header for encrypted file keystores.
pub const KEYSTORE_MAGIC_V1: &[u8; 16] = b"UMH_KEYSTORE_V1\0";

/// Trait defining operations for persisting and retrieving device cryptographic identity keys.
#[async_trait]
pub trait DeviceKeystore: Send + Sync {
    /// Loads an existing device keypair, or generates and stores a new one if none exists.
    async fn load_or_generate(&self) -> Result<DeviceIdentityKeypair, UMHError>;

    /// Stores a device identity keypair.
    async fn store_keypair(&self, keypair: &DeviceIdentityKeypair) -> Result<(), UMHError>;

    /// Returns the public identity of the stored device without loading private keys into memory,
    /// or `None` if no keypair is currently enrolled.
    async fn get_public_identity(&self) -> Result<Option<DevicePublicIdentity>, UMHError>;

    /// Securely removes the device identity keypair from storage.
    async fn delete_keypair(&self) -> Result<(), UMHError>;
}

/// In-memory implementation of `DeviceKeystore`, suitable for testing, ephemeral nodes, and relays.
#[derive(Default)]
pub struct MemoryKeystore {
    inner: Arc<RwLock<Option<DeviceIdentityKeypair>>>,
}

impl MemoryKeystore {
    /// Creates a new empty `MemoryKeystore`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(None)),
        }
    }
}

#[async_trait]
impl DeviceKeystore for MemoryKeystore {
    async fn load_or_generate(&self) -> Result<DeviceIdentityKeypair, UMHError> {
        let mut write_guard = self.inner.write().await;
        if let Some(ref existing) = *write_guard {
            let (sig_priv, agr_priv) = existing.export_private_keys();
            return Ok(DeviceIdentityKeypair::from_bytes(&sig_priv, &agr_priv));
        }

        let new_keypair = DeviceIdentityKeypair::generate();
        let (sig_priv, agr_priv) = new_keypair.export_private_keys();
        *write_guard = Some(DeviceIdentityKeypair::from_bytes(&sig_priv, &agr_priv));
        Ok(new_keypair)
    }

    async fn store_keypair(&self, keypair: &DeviceIdentityKeypair) -> Result<(), UMHError> {
        let mut write_guard = self.inner.write().await;
        let (sig_priv, agr_priv) = keypair.export_private_keys();
        *write_guard = Some(DeviceIdentityKeypair::from_bytes(&sig_priv, &agr_priv));
        Ok(())
    }

    async fn get_public_identity(&self) -> Result<Option<DevicePublicIdentity>, UMHError> {
        let read_guard = self.inner.read().await;
        Ok(read_guard
            .as_ref()
            .map(DeviceIdentityKeypair::public_identity))
    }

    async fn delete_keypair(&self) -> Result<(), UMHError> {
        let mut write_guard = self.inner.write().await;
        *write_guard = None;
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Zeroize)]
#[zeroize(drop)]
struct KeystoreSecretPayload {
    signing_private: [u8; 32],
    agreement_private: [u8; 32],
}

/// File-backed keystore storing private keys encrypted with ChaCha20-Poly1305 AEAD (`NFR-SEC-002`).
pub struct EncryptedFileKeystore {
    path: PathBuf,
    encryption_key: Zeroizing<[u8; 32]>,
}

impl EncryptedFileKeystore {
    /// Constructs a new `EncryptedFileKeystore` at the specified filesystem path
    /// using a 256-bit encryption key (e.g. derived from OS DPAPI, Keychain, or master passphrase).
    #[must_use]
    pub fn new(path: impl AsRef<Path>, encryption_key: [u8; 32]) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            encryption_key: Zeroizing::new(encryption_key),
        }
    }

    /// Constructs an `EncryptedFileKeystore` with an encryption key derived via BLAKE3 domain separation.
    #[must_use]
    pub fn with_derived_key(path: impl AsRef<Path>, master_secret: &[u8]) -> Self {
        let derived =
            crate::hash::derive_key("umh:keystore:storage-encryption-key-v1", master_secret);
        Self::new(path, derived)
    }
}

#[async_trait]
impl DeviceKeystore for EncryptedFileKeystore {
    async fn load_or_generate(&self) -> Result<DeviceIdentityKeypair, UMHError> {
        if tokio::fs::try_exists(&self.path).await.map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to probe keystore existence at {:?}: {e}",
                self.path
            ))
        })? {
            let file_bytes = tokio::fs::read(&self.path).await.map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed to read keystore file at {:?}: {e}",
                    self.path
                ))
            })?;

            if file_bytes.len() < KEYSTORE_MAGIC_V1.len() + 12 + 16 {
                return Err(UMHError::Crypto(
                    "Corrupt keystore: file is truncated".into(),
                ));
            }

            if &file_bytes[..KEYSTORE_MAGIC_V1.len()] != KEYSTORE_MAGIC_V1 {
                return Err(UMHError::Crypto("Invalid keystore magic header".into()));
            }

            let nonce_start = KEYSTORE_MAGIC_V1.len();
            let nonce_bytes = &file_bytes[nonce_start..nonce_start + 12];
            let ciphertext = &file_bytes[nonce_start + 12..];

            let cipher = ChaCha20Poly1305::new_from_slice(&*self.encryption_key)
                .map_err(|e| UMHError::Crypto(format!("Cipher initialization failed: {e}")))?;

            let nonce = Nonce::from_slice(nonce_bytes);
            let decrypted_bytes = cipher.decrypt(nonce, ciphertext).map_err(|e| {
                UMHError::Crypto(format!("Keystore decryption / auth tag failure: {e}"))
            })?;

            let payload: KeystoreSecretPayload =
                serde_json::from_slice(&decrypted_bytes).map_err(|e| {
                    UMHError::Crypto(format!("Failed to deserialize keystore payload: {e}"))
                })?;

            let keypair = DeviceIdentityKeypair::from_bytes(
                &payload.signing_private,
                &payload.agreement_private,
            );
            Ok(keypair)
        } else {
            let keypair = DeviceIdentityKeypair::generate();
            self.store_keypair(&keypair).await?;
            Ok(keypair)
        }
    }

    async fn store_keypair(&self, keypair: &DeviceIdentityKeypair) -> Result<(), UMHError> {
        let (sig_priv, agr_priv) = keypair.export_private_keys();
        let payload = KeystoreSecretPayload {
            signing_private: *sig_priv,
            agreement_private: *agr_priv,
        };

        let plaintext = serde_json::to_vec(&payload)
            .map_err(|e| UMHError::Internal(format!("Keystore serialization error: {e}")))?;

        let mut nonce_bytes = [0u8; 12];
        rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);

        let cipher = ChaCha20Poly1305::new_from_slice(&*self.encryption_key)
            .map_err(|e| UMHError::Crypto(format!("Cipher initialization failed: {e}")))?;

        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_slice())
            .map_err(|e| UMHError::Crypto(format!("Keystore encryption failed: {e}")))?;

        let mut output = Vec::with_capacity(KEYSTORE_MAGIC_V1.len() + 12 + ciphertext.len());
        output.extend_from_slice(KEYSTORE_MAGIC_V1);
        output.extend_from_slice(&nonce_bytes);
        output.extend_from_slice(&ciphertext);

        if let Some(parent) = self.path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed to create keystore parent directory {:?}: {e}",
                    parent
                ))
            })?;
        }

        tokio::fs::write(&self.path, output).await.map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to write encrypted keystore file at {:?}: {e}",
                self.path
            ))
        })?;

        // On Unix systems, enforce 0600 permissions
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let permissions = std::fs::Permissions::from_mode(0o600);
            let _ = tokio::fs::set_permissions(&self.path, permissions).await;
        }

        Ok(())
    }

    async fn get_public_identity(&self) -> Result<Option<DevicePublicIdentity>, UMHError> {
        if !tokio::fs::try_exists(&self.path).await.map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to probe keystore existence at {:?}: {e}",
                self.path
            ))
        })? {
            return Ok(None);
        }

        let keypair = self.load_or_generate().await?;
        Ok(Some(keypair.public_identity()))
    }

    async fn delete_keypair(&self) -> Result<(), UMHError> {
        if tokio::fs::try_exists(&self.path).await.map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to probe keystore existence at {:?}: {e}",
                self.path
            ))
        })? {
            tokio::fs::remove_file(&self.path).await.map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed to remove keystore file at {:?}: {e}",
                    self.path
                ))
            })?;
        }
        Ok(())
    }
}
