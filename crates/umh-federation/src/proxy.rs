//! Remote peer playback proxying and streaming delegation protocol (`FR-ADV-004`, `FR-STM-001`).

use serde::{Deserialize, Serialize};

use crate::error::{FederationError, FederationResult};
use crate::rbac::{FederatedCapabilityScope, FederatedCapabilityToken};
use crate::FederationPeerStatus;

/// Metadata describing an authorized remote playback session served across federation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedStreamDescriptor {
    /// Unique streaming session identifier.
    pub session_id: String,
    /// Originating media item identifier.
    pub media_id: String,
    /// Whether the peer client can Direct Play the remote container without transcoding.
    pub direct_play_supported: bool,
    /// Full URL where the client or proxy can stream the HLS playlist / segment pipeline.
    pub stream_url: String,
    /// Video transcode target profile (e.g., "1080p_hevc", "720p_h264", "direct").
    pub transcode_profile: String,
    /// Target stream bandwidth in kbps.
    pub bitrate_kbps: u32,
    /// Session expiration timestamp in Unix seconds.
    pub expires_at_sec: u64,
}

/// Request submitted by a peer hub to initiate remote playback proxying.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemotePlaybackRequest {
    /// Media identifier to stream.
    pub media_id: String,
    /// Capability token granting `StreamMedia(media_id)`.
    pub capability_token: FederatedCapabilityToken,
    /// Client device playback capabilities (e.g. codecs supported).
    pub supported_codecs: Vec<String>,
    /// Maximum client network bandwidth in kbps.
    pub max_bandwidth_kbps: Option<u32>,
}

/// Coordinator for cross-hub streaming authorization and proxy descriptor generation.
pub struct FederatedPlaybackProxy {
    local_hub_id: String,
    base_stream_url: String,
}

impl FederatedPlaybackProxy {
    /// Constructs a playback proxy coordinator.
    #[must_use]
    pub fn new(local_hub_id: String, base_stream_url: String) -> Self {
        Self {
            local_hub_id,
            base_stream_url,
        }
    }

    /// Authorizes a remote playback request and returns a stream descriptor.
    ///
    /// # Errors
    /// Returns `FederationError` on token expiration, invalid signature, or revoked status.
    pub fn authorize_stream(
        &self,
        request: &RemotePlaybackRequest,
        peer_status: FederationPeerStatus,
        peer_public_key_hex: &str,
        now_sec: u64,
    ) -> FederationResult<FederatedStreamDescriptor> {
        // Enforce peer status
        if peer_status != FederationPeerStatus::ConnectedReadOnly {
            return Err(FederationError::PeerRevoked {
                peer_id: request.capability_token.subject_peer_id.clone(),
                reason: format!("Peer status is {:?}; streaming denied", peer_status),
            });
        }

        // Verify capability token
        let required_scope = FederatedCapabilityScope::StreamMedia(request.media_id.clone());
        request.capability_token.verify_and_authorize(
            peer_public_key_hex,
            &request.capability_token.subject_peer_id,
            &required_scope,
            now_sec,
        )?;

        let session_id = hex::encode(
            blake3::hash(
                format!("{}:{}:{}", self.local_hub_id, request.media_id, now_sec).as_bytes(),
            )
            .as_bytes(),
        );

        let direct_play = request
            .supported_codecs
            .iter()
            .any(|c| c == "h264" || c == "hevc");
        let profile = if direct_play {
            "direct".to_string()
        } else {
            "1080p_h264".to_string()
        };

        let stream_url = format!(
            "{}/api/v1/federation/stream/{session_id}/master.m3u8?token={}",
            self.base_stream_url.trim_end_matches('/'),
            request.capability_token.token_id
        );

        Ok(FederatedStreamDescriptor {
            session_id,
            media_id: request.media_id.clone(),
            direct_play_supported: direct_play,
            stream_url,
            transcode_profile: profile,
            bitrate_kbps: request.max_bandwidth_kbps.unwrap_or(8000),
            expires_at_sec: now_sec + 14400, // 4-hour streaming session window
        })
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
    fn test_proxy_transcode_selection_and_revocation() {
        let key = generate_key(40);
        let pubkey_hex = hex::encode(key.verifying_key().as_bytes());
        let now = 3_000_000;

        let proxy = FederatedPlaybackProxy::new(
            "hub_alpha".to_string(),
            "https://alpha.example.com".to_string(),
        );

        let token = FederatedCapabilityToken::issue(
            &key,
            "hub_alpha".to_string(),
            "hub_beta".to_string(),
            vec![FederatedCapabilityScope::StreamMedia(
                "media_vp9".to_string(),
            )],
            3600,
            now,
        )
        .expect("Valid token");

        let req_transcode = RemotePlaybackRequest {
            media_id: "media_vp9".to_string(),
            capability_token: token.clone(),
            supported_codecs: vec!["vp9".to_string(), "opus".to_string()],
            max_bandwidth_kbps: Some(4000),
        };

        // When status is Revoked -> error
        let err_revoked = proxy
            .authorize_stream(
                &req_transcode,
                FederationPeerStatus::Revoked,
                &pubkey_hex,
                now + 10,
            )
            .unwrap_err();
        assert!(matches!(err_revoked, FederationError::PeerRevoked { .. }));

        // Transcode fallback profile
        let desc = proxy
            .authorize_stream(
                &req_transcode,
                FederationPeerStatus::ConnectedReadOnly,
                &pubkey_hex,
                now + 10,
            )
            .expect("Stream authorized");

        assert!(!desc.direct_play_supported);
        assert_eq!(desc.transcode_profile, "1080p_h264");
        assert_eq!(desc.bitrate_kbps, 4000);
    }
}
