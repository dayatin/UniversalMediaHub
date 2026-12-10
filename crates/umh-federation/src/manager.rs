//! Centralized federation coordinator managing peers, pairing, catalogs, and unilateral revocation.

use ed25519_dalek::SigningKey;
use std::collections::HashMap;
use std::sync::RwLock;

use crate::audit::{FederationAuditEventType, FederationAuditLedger};
use crate::catalog::{CatalogSyncEngine, FederatedCatalogSnapshot};
use crate::error::{FederationError, FederationResult};
use crate::pairing::{
    FederatedPeerRecord, FederationInvitation, FederationLinkProposal, PairingCoordinator,
};
use crate::proxy::{FederatedPlaybackProxy, FederatedStreamDescriptor, RemotePlaybackRequest};
use crate::revocation::FederationRevocationEngine;
use crate::FederationPeerStatus;

/// The central federation manager orchestrating multi-hub pairing, catalogs, streaming, and revocation.
pub struct FederationManager {
    local_hub_id: String,
    local_public_key: String,
    pairing: PairingCoordinator,
    catalog: RwLock<CatalogSyncEngine>,
    revocation: RwLock<FederationRevocationEngine>,
    audit: RwLock<FederationAuditLedger>,
    proxy: FederatedPlaybackProxy,
    peers: RwLock<HashMap<String, FederatedPeerRecord>>,
}

impl FederationManager {
    /// Constructs a new federation manager for this host hub.
    #[must_use]
    pub fn new(
        signing_key: SigningKey,
        local_hub_id: String,
        local_name: String,
        endpoint_url: String,
    ) -> Self {
        let local_public_key = hex::encode(signing_key.verifying_key().as_bytes());
        let pairing = PairingCoordinator::new(
            signing_key,
            local_hub_id.clone(),
            local_name,
            endpoint_url.clone(),
        );
        let proxy = FederatedPlaybackProxy::new(local_hub_id.clone(), endpoint_url);

        Self {
            local_hub_id,
            local_public_key,
            pairing,
            catalog: RwLock::new(CatalogSyncEngine::new()),
            revocation: RwLock::new(FederationRevocationEngine::new()),
            audit: RwLock::new(FederationAuditLedger::new()),
            proxy,
            peers: RwLock::new(HashMap::new()),
        }
    }

    /// Access local hub ID.
    #[must_use]
    pub fn local_hub_id(&self) -> &str {
        &self.local_hub_id
    }

    /// Generates an invitation token to invite an external hub into federation.
    pub fn create_invitation(&self, ttl_seconds: u64, now_sec: u64) -> FederationInvitation {
        let invite = self.pairing.create_invitation(ttl_seconds, now_sec);

        if let Ok(mut audit) = self.audit.write() {
            let mut details = HashMap::new();
            details.insert("invitation_id".to_string(), invite.invitation_id.clone());
            details.insert("expires_at".to_string(), invite.expires_at_sec.to_string());
            audit.record_event(
                FederationAuditEventType::InvitationCreated,
                &invite.inviter_hub_id,
                "local_admin",
                details,
                now_sec,
            );
        }

        invite
    }

    /// Generates a link proposal in response to an invitation.
    ///
    /// # Errors
    /// Returns `FederationError` if the invitation is invalid or expired.
    pub fn respond_to_invitation(
        &self,
        invitation: &FederationInvitation,
        shared_libraries: Vec<String>,
        now_sec: u64,
    ) -> FederationResult<FederationLinkProposal> {
        self.pairing
            .respond_to_invitation(invitation, shared_libraries, now_sec)
    }

    /// Accepts a link proposal and establishes a verified peer record.
    ///
    /// # Errors
    /// Returns `FederationError` if proposal verification fails.
    pub fn accept_proposal(
        &self,
        proposal: &FederationLinkProposal,
        now_sec: u64,
    ) -> FederationResult<FederatedPeerRecord> {
        let peer_record = self.pairing.accept_proposal(proposal, now_sec)?;
        let peer_id = peer_record.peer_hub_id.clone();

        {
            let mut peers = self
                .peers
                .write()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            peers.insert(peer_id.clone(), peer_record.clone());
        }

        if let Ok(mut audit) = self.audit.write() {
            let mut details = HashMap::new();
            details.insert("peer_name".to_string(), peer_record.peer_name.clone());
            details.insert(
                "shared_libs".to_string(),
                peer_record.shared_libraries.len().to_string(),
            );
            audit.record_event(
                FederationAuditEventType::PairingEstablished,
                &peer_id,
                "local_admin",
                details,
                now_sec,
            );
        }

        Ok(peer_record)
    }

    /// Restores a previously persisted peer record from durable storage (e.g., SQLite on startup).
    ///
    /// # Errors
    /// Returns `FederationError` if an internal lock is poisoned.
    pub fn hydrate_peer(&self, peer_record: FederatedPeerRecord) -> FederationResult<()> {
        let peer_id = peer_record.peer_hub_id.clone();
        let is_revoked = peer_record.status == FederationPeerStatus::Revoked;
        {
            let mut peers = self
                .peers
                .write()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            peers.insert(peer_id.clone(), peer_record);
        }
        if is_revoked {
            let mut rev = self
                .revocation
                .write()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            rev.revoke_link(&peer_id, "Restored revoked peer from storage", "system", 0);
        }
        Ok(())
    }

    /// Marks a peer hub temporarily offline in the catalog engine without deleting cached metadata.
    pub fn mark_peer_offline(&self, peer_id: &str) {
        if let Ok(mut cat) = self.catalog.write() {
            cat.mark_peer_offline(peer_id);
        }
    }

    /// Ingests and caches a catalog snapshot received from a federated peer.
    ///
    /// # Errors
    /// Returns `FederationError` on unknown peer, revocation, or signature mismatch.
    pub fn ingest_catalog_snapshot(
        &self,
        snapshot: FederatedCatalogSnapshot,
        now_sec: u64,
    ) -> FederationResult<()> {
        let peer_id = snapshot.origin_hub_id.clone();

        // Verify peer exists and is not revoked
        let peer = {
            let peers = self
                .peers
                .read()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            peers
                .get(&peer_id)
                .cloned()
                .ok_or_else(|| FederationError::PeerNotFound(peer_id.clone()))?
        };

        {
            let rev = self
                .revocation
                .read()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            rev.check_peer_status(&peer_id)?;
        }

        {
            let mut cat = self
                .catalog
                .write()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            cat.ingest_snapshot(snapshot.clone(), &peer.public_key)?;
        }

        if let Ok(mut audit) = self.audit.write() {
            let mut details = HashMap::new();
            details.insert(
                "libraries_count".to_string(),
                snapshot.libraries.len().to_string(),
            );
            details.insert("items_count".to_string(), snapshot.items.len().to_string());
            audit.record_event(
                FederationAuditEventType::CatalogSynchronized,
                &peer_id,
                "sync_worker",
                details,
                now_sec,
            );
        }

        Ok(())
    }

    /// Authorizes a remote playback stream request from a federated peer.
    ///
    /// # Errors
    /// Returns `FederationError` on token failure or revoked link.
    pub fn authorize_playback(
        &self,
        request: &RemotePlaybackRequest,
        now_sec: u64,
    ) -> FederationResult<FederatedStreamDescriptor> {
        let peer_id = &request.capability_token.subject_peer_id;

        let peer = {
            let peers = self
                .peers
                .read()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            peers
                .get(peer_id)
                .cloned()
                .ok_or_else(|| FederationError::PeerNotFound(peer_id.clone()))?
        };

        let status = {
            let rev = self
                .revocation
                .read()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            rev.check_peer_status(peer_id)?
        };

        let issuer_key = if request.capability_token.issuer_hub_id == self.local_hub_id {
            &self.local_public_key
        } else {
            &peer.public_key
        };

        let descriptor = self
            .proxy
            .authorize_stream(request, status, issuer_key, now_sec)?;

        if let Ok(mut audit) = self.audit.write() {
            let mut details = HashMap::new();
            details.insert("media_id".to_string(), request.media_id.clone());
            details.insert("session_id".to_string(), descriptor.session_id.clone());
            audit.record_event(
                FederationAuditEventType::StreamRequested,
                peer_id,
                "remote_peer",
                details,
                now_sec,
            );
        }

        Ok(descriptor)
    }

    /// Unilaterally severs the federation link to a peer hub immediately (`<= 2s`).
    ///
    /// # Errors
    /// Returns `FederationError` on internal failure.
    pub fn revoke_peer(
        &self,
        peer_hub_id: &str,
        reason: impl Into<String>,
        admin_identity: impl Into<String>,
        now_sec: u64,
    ) -> FederationResult<()> {
        let reason_str = reason.into();
        let admin_str = admin_identity.into();

        {
            let mut rev = self
                .revocation
                .write()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            rev.revoke_link(peer_hub_id, reason_str.clone(), admin_str.clone(), now_sec);
        }

        {
            let mut peers = self
                .peers
                .write()
                .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
            if let Some(peer) = peers.get_mut(peer_hub_id) {
                peer.status = FederationPeerStatus::Revoked;
            }
        }

        if let Ok(mut audit) = self.audit.write() {
            let mut details = HashMap::new();
            details.insert("reason".to_string(), reason_str);
            audit.record_event(
                FederationAuditEventType::LinkRevoked,
                peer_hub_id,
                admin_str,
                details,
                now_sec,
            );
        }

        Ok(())
    }

    /// Verifies the mathematical integrity of the BLAKE3 audit hash chain.
    ///
    /// # Errors
    /// Returns `FederationError::TamperedAuditChain` if hash chain is broken.
    pub fn verify_audit_log(&self) -> FederationResult<()> {
        let audit = self
            .audit
            .read()
            .map_err(|e| FederationError::Internal(format!("Lock poison: {e}")))?;
        audit.verify_integrity()
    }

    /// Lists all established peer hubs and their live statuses.
    #[must_use]
    pub fn list_peers(&self) -> Vec<FederatedPeerRecord> {
        let peers = match self.peers.read() {
            Ok(p) => p,
            Err(_) => return Vec::new(),
        };
        peers.values().cloned().collect()
    }
}
