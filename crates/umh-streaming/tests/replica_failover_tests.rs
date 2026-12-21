//! Integration tests for distributed replica ranking & multi-source streaming failover (`Subphase 5.1.2`).

use umh_streaming::{
    rank_media_replicas, MediaReplicaCandidate, MultiSourceFailoverCoordinator,
    PlaybackFailoverContext, ReplicaAvailability, ReplicaTransportTier,
};

fn replica(
    id: &str,
    tier: ReplicaTransportTier,
    availability: ReplicaAvailability,
    rtt_ms: u32,
    direct_play: bool,
) -> MediaReplicaCandidate {
    MediaReplicaCandidate {
        replica_id: id.to_string(),
        node_id: format!("node-{id}"),
        source_id: format!("src-{id}"),
        stream_url: format!("https://{id}.example/stream/master.m3u8"),
        transport_tier: tier,
        availability,
        rtt_ms,
        supports_direct_play: direct_play,
        blake3_hash: Some("abcdef0123456789".to_string()),
    }
}

#[test]
fn replica_ranker_prefers_online_local_and_filters_offline() {
    let candidates = vec![
        replica(
            "cloud",
            ReplicaTransportTier::CloudObject,
            ReplicaAvailability::Online,
            40,
            true,
        ),
        replica(
            "offline_lan",
            ReplicaTransportTier::DirectLan,
            ReplicaAvailability::Offline,
            1,
            true,
        ),
        replica(
            "relay",
            ReplicaTransportTier::BlindRelay,
            ReplicaAvailability::Online,
            25,
            true,
        ),
        replica(
            "lan",
            ReplicaTransportTier::DirectLan,
            ReplicaAvailability::Online,
            3,
            true,
        ),
        replica(
            "overlay",
            ReplicaTransportTier::OverlayMesh,
            ReplicaAvailability::Online,
            15,
            true,
        ),
        replica(
            "degraded_lan",
            ReplicaTransportTier::DirectLan,
            ReplicaAvailability::Degraded,
            2,
            true,
        ),
    ];

    let ranked = rank_media_replicas(&candidates);
    let ids: Vec<&str> = ranked.iter().map(|r| r.replica_id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["lan", "overlay", "relay", "cloud", "degraded_lan"]
    );
}

#[test]
fn mid_session_failover_preserves_seek_audio_subtitles_and_exhausts_cleanly() {
    let candidates = vec![
        replica(
            "lan_pc",
            ReplicaTransportTier::DirectLan,
            ReplicaAvailability::Online,
            4,
            true,
        ),
        replica(
            "nas_tailscale",
            ReplicaTransportTier::OverlayMesh,
            ReplicaAvailability::Online,
            18,
            true,
        ),
        replica(
            "offline_cache",
            ReplicaTransportTier::OfflineLocalCache,
            ReplicaAvailability::Online,
            0,
            true,
        ),
    ];

    let mut coord = MultiSourceFailoverCoordinator::new(&candidates);
    let first = coord.select_initial().expect("initial");
    assert_eq!(first.replica_id, "offline_cache");

    let ctx = PlaybackFailoverContext {
        resume_position_secs: 1425,
        selected_audio_track: Some("en-ac3-5.1".to_string()),
        selected_subtitle_track: Some("en-vtt".to_string()),
        active_abr_tier_index: 1,
    };

    // Drop offline_cache -> fails over to lan_pc preserving context
    let d1 = coord
        .failover_on_source_drop("offline_cache", ctx.clone())
        .expect("failover 1");
    assert_eq!(d1.selected_replica.replica_id, "lan_pc");
    assert_eq!(d1.failover_count, 1);
    assert_eq!(d1.preserved_context, ctx);

    // Drop lan_pc -> fails over to nas_tailscale preserving context
    let d2 = coord
        .failover_on_source_drop("lan_pc", ctx.clone())
        .expect("failover 2");
    assert_eq!(d2.selected_replica.replica_id, "nas_tailscale");
    assert_eq!(d2.failover_count, 2);
    assert_eq!(
        d2.preserved_context.selected_subtitle_track.as_deref(),
        Some("en-vtt")
    );

    // Drop last replica -> returns error cleanly without panic
    assert!(coord.failover_on_source_drop("nas_tailscale", ctx).is_err());
}
