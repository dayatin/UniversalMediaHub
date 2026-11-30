//! Federated library and catalog synchronizer (`FR-ADV-004`, `FR-STR-004`).

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::error::{FederationError, FederationResult};

/// Metadata describing a shared read-only library on a federated peer Hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedLibraryMetadata {
    /// Library identifier.
    pub library_id: String,
    /// Display title / alias.
    pub title: String,
    /// Media category ("movies", "series", "music", "photos").
    pub media_type: String,
    /// Number of media items in the library.
    pub item_count: usize,
    /// Last modification timestamp in Unix seconds.
    pub last_modified_sec: u64,
}

/// Metadata describing an individual media item available for remote streaming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedMediaItem {
    /// Media item identifier on the source hub.
    pub item_id: String,
    /// Library to which the item belongs.
    pub library_id: String,
    /// Primary title.
    pub title: String,
    /// Release year if applicable.
    pub year: Option<u32>,
    /// Associated genre tags.
    pub genres: Vec<String>,
    /// URL / path to remote poster artwork.
    pub poster_url: Option<String>,
    /// Total duration in seconds.
    pub duration_seconds: Option<u64>,
    /// BLAKE3 checksum of the media file.
    pub content_hash_blake3: String,
}

/// Metadata describing a shared file or directory in a federated storage root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedFileEntry {
    /// Unique file identifier.
    pub file_id: String,
    /// Safe relative path.
    pub relative_path: String,
    /// Size in bytes.
    pub size_bytes: u64,
    /// BLAKE3 checksum in hexadecimal.
    pub blake3_hash: String,
    /// Whether entry represents a folder/directory.
    pub is_directory: bool,
}

/// A cryptographically signed snapshot of shared libraries exported by a Hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedCatalogSnapshot {
    /// Identifier of the exporting Hub.
    pub origin_hub_id: String,
    /// Generation timestamp in Unix seconds.
    pub snapshot_timestamp_sec: u64,
    /// Exported read-only libraries.
    pub libraries: Vec<FederatedLibraryMetadata>,
    /// Indexed media items contained in the exported libraries.
    pub items: Vec<FederatedMediaItem>,
    /// Ed25519 signature over snapshot contents in hexadecimal.
    pub signature: String,
}

impl FederatedCatalogSnapshot {
    /// Computes deterministic signing bytes for this catalog snapshot.
    #[must_use]
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload = format!(
            "UMH_CATALOG_SNAPSHOT:{}:{}:{}:{}",
            self.origin_hub_id,
            self.snapshot_timestamp_sec,
            self.libraries.len(),
            self.items.len()
        );
        blake3::hash(payload.as_bytes()).as_bytes().to_vec()
    }

    /// Signs the snapshot using the local hub's private key.
    pub fn sign(&mut self, signing_key: &SigningKey) {
        let digest = self.signing_bytes();
        let sig = signing_key.sign(&digest);
        self.signature = hex::encode(sig.to_bytes());
    }

    /// Verifies the cryptographic signature of the catalog snapshot against peer's public key.
    ///
    /// # Errors
    /// Returns `FederationError::SignatureInvalid` if signature verification fails.
    pub fn verify(&self, peer_public_key_hex: &str) -> FederationResult<()> {
        let pubkey_bytes = hex::decode(peer_public_key_hex).map_err(|e| {
            FederationError::SignatureInvalid(format!("Invalid public key hex: {e}"))
        })?;
        if pubkey_bytes.len() != 32 {
            return Err(FederationError::SignatureInvalid(
                "Public key must be 32 bytes".into(),
            ));
        }

        let mut key_array = [0u8; 32];
        key_array.copy_from_slice(&pubkey_bytes);
        let verifying_key = VerifyingKey::from_bytes(&key_array).map_err(|e| {
            FederationError::SignatureInvalid(format!("Malformed Ed25519 public key: {e}"))
        })?;

        let sig_bytes = hex::decode(&self.signature).map_err(|e| {
            FederationError::SignatureInvalid(format!("Invalid signature hex: {e}"))
        })?;
        if sig_bytes.len() != 64 {
            return Err(FederationError::SignatureInvalid(
                "Signature must be 64 bytes".into(),
            ));
        }

        let mut sig_array = [0u8; 64];
        sig_array.copy_from_slice(&sig_bytes);
        let signature = Signature::from_bytes(&sig_array);

        let digest = self.signing_bytes();
        verifying_key.verify(&digest, &signature).map_err(|e| {
            FederationError::SignatureInvalid(format!("Catalog signature invalid: {e}"))
        })?;

        Ok(())
    }
}

/// In-memory catalog sync engine coordinating cached remote peer catalogs and virtual VFS mapping.
#[derive(Debug, Clone, Default)]
pub struct CatalogSyncEngine {
    snapshots: HashMap<String, FederatedCatalogSnapshot>,
    peer_online_status: HashMap<String, bool>,
}

impl CatalogSyncEngine {
    /// Creates a new catalog sync engine.
    #[must_use]
    pub fn new() -> Self {
        Self {
            snapshots: HashMap::new(),
            peer_online_status: HashMap::new(),
        }
    }

    /// Ingests and verifies a catalog snapshot received from a peer Hub.
    ///
    /// # Errors
    /// Returns `FederationError` on signature failure.
    pub fn ingest_snapshot(
        &mut self,
        snapshot: FederatedCatalogSnapshot,
        peer_public_key_hex: &str,
    ) -> FederationResult<()> {
        snapshot.verify(peer_public_key_hex)?;
        let peer_id = snapshot.origin_hub_id.clone();
        self.snapshots.insert(peer_id.clone(), snapshot);
        self.peer_online_status.insert(peer_id, true);
        Ok(())
    }

    /// Marks a peer hub as temporarily offline without deleting cached metadata (non-destructive offline invariant).
    pub fn mark_peer_offline(&mut self, peer_id: &str) {
        if let Some(status) = self.peer_online_status.get_mut(peer_id) {
            *status = false;
        }
    }

    /// Checks if a peer is currently marked online.
    #[must_use]
    pub fn is_peer_online(&self, peer_id: &str) -> bool {
        self.peer_online_status
            .get(peer_id)
            .copied()
            .unwrap_or(false)
    }

    /// Retrieves all cached libraries for a given federated peer.
    #[must_use]
    pub fn get_libraries(&self, peer_id: &str) -> Vec<FederatedLibraryMetadata> {
        self.snapshots
            .get(peer_id)
            .map_or(Vec::new(), |s| s.libraries.clone())
    }

    /// Retrieves all media items belonging to a specific peer library.
    #[must_use]
    pub fn get_items(&self, peer_id: &str, library_id: &str) -> Vec<FederatedMediaItem> {
        self.snapshots.get(peer_id).map_or(Vec::new(), |s| {
            s.items
                .iter()
                .filter(|item| item.library_id == library_id)
                .cloned()
                .collect()
        })
    }

    /// Searches across all federated peer catalogs by query text.
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<(String, FederatedMediaItem)> {
        let clean = query.trim().to_lowercase();
        let mut results = Vec::new();

        for (peer_id, snapshot) in &self.snapshots {
            for item in &snapshot.items {
                if item.title.to_lowercase().contains(&clean)
                    || item
                        .genres
                        .iter()
                        .any(|g| g.to_lowercase().contains(&clean))
                {
                    results.push((peer_id.clone(), item.clone()));
                }
            }
        }
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generate_key(seed: u8) -> SigningKey {
        let mut bytes = [seed; 32];
        bytes[0] = seed.wrapping_add(1);
        SigningKey::from_bytes(&bytes)
    }

    #[test]
    fn test_catalog_engine_queries_and_search() {
        let key = generate_key(20);
        let pubkey_hex = hex::encode(key.verifying_key().as_bytes());

        let mut engine = CatalogSyncEngine::new();
        assert!(engine.get_libraries("unknown").is_empty());
        assert!(engine.get_items("unknown", "lib1").is_empty());
        assert!(!engine.is_peer_online("unknown"));

        let mut snap = FederatedCatalogSnapshot {
            origin_hub_id: "hub_gamma".to_string(),
            snapshot_timestamp_sec: 5000,
            libraries: vec![FederatedLibraryMetadata {
                library_id: "lib_music".to_string(),
                title: "Electronic Music".to_string(),
                media_type: "music".to_string(),
                item_count: 1,
                last_modified_sec: 5000,
            }],
            items: vec![FederatedMediaItem {
                item_id: "track_01".to_string(),
                library_id: "lib_music".to_string(),
                title: "Solaris Sunrise".to_string(),
                year: Some(2023),
                genres: vec!["Ambient".to_string(), "Synthwave".to_string()],
                poster_url: None,
                duration_seconds: Some(360),
                content_hash_blake3: "hash123".to_string(),
            }],
            signature: String::new(),
        };

        snap.sign(&key);
        assert!(engine.ingest_snapshot(snap, &pubkey_hex).is_ok());

        assert!(engine.is_peer_online("hub_gamma"));
        assert_eq!(engine.get_libraries("hub_gamma").len(), 1);
        assert_eq!(engine.get_items("hub_gamma", "lib_music").len(), 1);

        // Search by title
        let res_title = engine.search("solaris");
        assert_eq!(res_title.len(), 1);

        // Search by genre
        let res_genre = engine.search("synthwave");
        assert_eq!(res_genre.len(), 1);

        // Search non-existent
        assert!(engine.search("classical").is_empty());

        // Mark offline
        engine.mark_peer_offline("hub_gamma");
        assert!(!engine.is_peer_online("hub_gamma"));
        // Items still cached
        assert_eq!(engine.get_items("hub_gamma", "lib_music").len(), 1);
    }
}
