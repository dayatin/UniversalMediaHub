//! Cross-hub secure read-only chunked file transfer (`FR-ADV-004`, `FR-STR-002`).

use serde::{Deserialize, Serialize};

use crate::error::{FederationError, FederationResult};
use crate::rbac::{FederatedCapabilityScope, FederatedCapabilityToken};

/// Metadata and integrity manifest for a shared file available for remote download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedFileManifest {
    /// Remote file identifier.
    pub file_id: String,
    /// Safe filename.
    pub filename: String,
    /// Total file size in bytes.
    pub total_size_bytes: u64,
    /// Size of each chunk in bytes (default: 1 MiB).
    pub chunk_size_bytes: usize,
    /// Total count of chunks.
    pub total_chunks: usize,
    /// BLAKE3 checksums for every individual chunk.
    pub chunk_hashes_blake3: Vec<String>,
    /// Overall file BLAKE3 checksum.
    pub file_hash_blake3: String,
}

impl FederatedFileManifest {
    /// Constructs and validates a file transfer manifest from raw file bytes.
    ///
    /// # Errors
    /// Returns `FederationError::ReadOnlyViolation` if filename contains illegal path traversal sequences.
    pub fn create(
        file_id: String,
        filename: String,
        file_bytes: &[u8],
        chunk_size: usize,
    ) -> FederationResult<Self> {
        if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
            return Err(FederationError::ReadOnlyViolation(
                "Illegal path traversal characters detected in shared filename".to_string(),
            ));
        }

        let chunk_size = chunk_size.max(64 * 1024); // Minimum 64 KB
        let total_size_bytes = file_bytes.len() as u64;
        let mut chunk_hashes = Vec::new();

        for chunk in file_bytes.chunks(chunk_size) {
            let hash = hex::encode(blake3::hash(chunk).as_bytes());
            chunk_hashes.push(hash);
        }

        let file_hash_blake3 = hex::encode(blake3::hash(file_bytes).as_bytes());
        let total_chunks = chunk_hashes.len();

        Ok(Self {
            file_id,
            filename,
            total_size_bytes,
            chunk_size_bytes: chunk_size,
            total_chunks,
            chunk_hashes_blake3: chunk_hashes,
            file_hash_blake3,
        })
    }
}

/// A single payload chunk transferred across federation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedFileChunk {
    /// File identifier.
    pub file_id: String,
    /// 0-based chunk index.
    pub chunk_index: usize,
    /// Chunk payload bytes.
    pub data: Vec<u8>,
    /// BLAKE3 checksum of this chunk in hexadecimal.
    pub chunk_hash_blake3: String,
}

impl FederatedFileChunk {
    /// Verifies the integrity of this chunk against its declared hash.
    #[must_use]
    pub fn verify_integrity(&self) -> bool {
        let calc = hex::encode(blake3::hash(&self.data).as_bytes());
        calc.eq_ignore_ascii_case(&self.chunk_hash_blake3)
    }
}

/// File transfer server enforcing capability tokens and read-only invariants.
pub struct FederatedTransferServer;

impl FederatedTransferServer {
    /// Serves a specific chunk from an authorized file.
    ///
    /// # Errors
    /// Returns `FederationError` if capability token is invalid or chunk index is out of bounds.
    pub fn get_chunk(
        manifest: &FederatedFileManifest,
        file_bytes: &[u8],
        chunk_index: usize,
        token: &FederatedCapabilityToken,
        peer_public_key_hex: &str,
        now_sec: u64,
    ) -> FederationResult<FederatedFileChunk> {
        let required_scope = FederatedCapabilityScope::DownloadFile(manifest.file_id.clone());
        token.verify_and_authorize(
            peer_public_key_hex,
            &token.subject_peer_id,
            &required_scope,
            now_sec,
        )?;

        if chunk_index >= manifest.total_chunks {
            return Err(FederationError::Internal(format!(
                "Chunk index {} out of bounds (total chunks: {})",
                chunk_index, manifest.total_chunks
            )));
        }

        let start = chunk_index * manifest.chunk_size_bytes;
        let end = (start + manifest.chunk_size_bytes).min(file_bytes.len());
        let data = file_bytes[start..end].to_vec();
        let chunk_hash_blake3 = manifest.chunk_hashes_blake3[chunk_index].clone();

        let chunk = FederatedFileChunk {
            file_id: manifest.file_id.clone(),
            chunk_index,
            data,
            chunk_hash_blake3,
        };

        if !chunk.verify_integrity() {
            return Err(FederationError::Internal(
                "Chunk checksum verification failed".into(),
            ));
        }

        Ok(chunk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    fn generate_key(seed: u8) -> SigningKey {
        let mut bytes = [seed; 32];
        bytes[0] = seed.wrapping_add(1);
        SigningKey::from_bytes(&bytes)
    }

    #[test]
    fn test_chunk_transfer_bounds_and_integrity() {
        let key = generate_key(50);
        let pubkey_hex = hex::encode(key.verifying_key().as_bytes());
        let now = 4_000_000;

        let payload = vec![0x42u8; 192 * 1024]; // 192 KB
        let manifest = FederatedFileManifest::create(
            "file1".to_string(),
            "hello.bin".to_string(),
            &payload,
            64 * 1024, // 64 KB per chunk -> 3 chunks
        )
        .expect("Manifest created");

        assert_eq!(manifest.total_chunks, 3);

        let token = FederatedCapabilityToken::issue(
            &key,
            "hub_alpha".to_string(),
            "hub_beta".to_string(),
            vec![FederatedCapabilityScope::DownloadFile("file1".to_string())],
            3600,
            now,
        )
        .expect("Token issued");

        // Chunk 0
        let c0 = FederatedTransferServer::get_chunk(
            &manifest,
            &payload,
            0,
            &token,
            &pubkey_hex,
            now + 10,
        )
        .expect("Chunk 0");
        assert_eq!(c0.data.len(), 64 * 1024);
        assert!(c0.verify_integrity());

        // Out of bounds chunk 3
        let err_oob = FederatedTransferServer::get_chunk(
            &manifest,
            &payload,
            3,
            &token,
            &pubkey_hex,
            now + 10,
        )
        .unwrap_err();
        assert!(matches!(err_oob, FederationError::Internal(_)));
    }
}
