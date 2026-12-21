//! Unit & live-socket integration tests for `TransportManager` (`Subphase 2.1.1`, `GAP-03`).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;
use umh_networking::{
    classify_endpoint_kind, MeshCandidateProber, MeshTransportKind, NetworkError, Result,
    TransportCandidate, TransportManager, TransportManagerConfig,
};

struct MockProber {
    results: HashMap<String, Result<u64>>,
}

#[async_trait::async_trait]
impl MeshCandidateProber for MockProber {
    async fn probe(&self, candidate: &TransportCandidate, _timeout: Duration) -> Result<u64> {
        match self.results.get(&candidate.endpoint) {
            Some(Ok(rtt)) => Ok(*rtt),
            Some(Err(err)) => Err(NetworkError::Transport(err.to_string())),
            None => Err(NetworkError::Transport("unreachable".to_string())),
        }
    }
}

#[tokio::test]
async fn transport_manager_prioritizes_direct_lan_over_faster_relay_and_overlay() {
    let lan_addr: SocketAddr = "192.168.1.50:8080".parse().expect("lan addr");
    let relay_addr: SocketAddr = "203.0.113.10:8443".parse().expect("relay addr");

    let mut results = HashMap::new();
    results.insert(lan_addr.to_string(), Ok(12));
    results.insert("https://node.tailnet.ts.net".to_string(), Ok(5));
    results.insert(relay_addr.to_string(), Ok(2));

    let mgr =
        TransportManager::with_prober(TransportManagerConfig::default(), MockProber { results });
    let selection = mgr
        .select_best_candidate(&[
            TransportCandidate::blind_relay(relay_addr.to_string(), Some(relay_addr)),
            TransportCandidate::overlay("https://node.tailnet.ts.net", None, "tailscale"),
            TransportCandidate::lan(lan_addr),
        ])
        .await
        .expect("select best");

    assert_eq!(selection.selected.kind, MeshTransportKind::DirectLan);
    assert_eq!(selection.rtt_ms, 12);
    assert!(!selection.diagnostics.fallback_used);
    assert!(selection.diagnostics.fallback_reason.is_none());
    assert_eq!(selection.diagnostics.probes.len(), 3);
}

#[tokio::test]
async fn transport_manager_falls_back_to_blind_relay_with_diagnostics_when_direct_paths_fail() {
    let lan_addr: SocketAddr = "192.168.1.50:8080".parse().expect("lan addr");
    let relay_addr: SocketAddr = "203.0.113.10:8443".parse().expect("relay addr");

    let mut results = HashMap::new();
    results.insert(
        lan_addr.to_string(),
        Err(NetworkError::Transport("LAN unreachable".to_string())),
    );
    results.insert(
        "https://node.tailnet.ts.net".to_string(),
        Err(NetworkError::Transport("Tailscale down".to_string())),
    );
    results.insert(relay_addr.to_string(), Ok(45));

    let mgr =
        TransportManager::with_prober(TransportManagerConfig::default(), MockProber { results });
    let selection = mgr
        .select_best_candidate(&[
            TransportCandidate::lan(lan_addr),
            TransportCandidate::overlay("https://node.tailnet.ts.net", None, "tailscale"),
            TransportCandidate::blind_relay(relay_addr.to_string(), Some(relay_addr)),
        ])
        .await
        .expect("fallback to relay");

    assert_eq!(selection.selected.kind, MeshTransportKind::BlindRelay);
    assert!(selection.diagnostics.fallback_used);
    let reason = selection
        .diagnostics
        .fallback_reason
        .as_deref()
        .unwrap_or("");
    assert!(reason.contains("Direct LAN"));
    assert!(reason.contains("Overlay"));
    assert_eq!(
        mgr.last_diagnostics().and_then(|d| d.active_tier),
        Some(MeshTransportKind::BlindRelay)
    );
}

#[tokio::test]
async fn transport_manager_probes_live_tcp_listeners_and_ranks_overlay_when_lan_down() {
    // Bind a live loopback TCP listener simulating an active overlay socket
    let overlay_listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind overlay listener");
    let overlay_addr = overlay_listener.local_addr().expect("overlay addr");

    // Bind and immediately drop a listener to guarantee a closed LAN port
    let closed_listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind temp listener");
    let closed_lan_addr = closed_listener.local_addr().expect("closed addr");
    drop(closed_listener);

    let accept_task = tokio::spawn(async move {
        let _ = overlay_listener.accept().await;
    });

    let mgr = TransportManager::new(TransportManagerConfig {
        candidate_timeout: Duration::from_secs(2),
        overall_timeout: Duration::from_secs(4),
    });

    let selection = mgr
        .select_best_candidate(&[
            TransportCandidate::lan(closed_lan_addr),
            TransportCandidate::overlay(overlay_addr.to_string(), Some(overlay_addr), "tailscale"),
            TransportCandidate::webrtc_p2p("webrtc://peer_demo"),
        ])
        .await
        .expect("select live overlay");

    let _ = accept_task.await;
    assert_eq!(selection.selected.kind, MeshTransportKind::Overlay);
    assert!(!selection.diagnostics.fallback_used);
}

#[test]
fn classify_endpoint_kind_maps_lan_overlay_webrtc_and_relay_accurately() {
    assert_eq!(
        classify_endpoint_kind("http://192.168.0.111:8080"),
        MeshTransportKind::DirectLan
    );
    assert_eq!(
        classify_endpoint_kind("http://127.0.0.1:8080"),
        MeshTransportKind::DirectLan
    );
    assert_eq!(
        classify_endpoint_kind("https://daya.tail393c57.ts.net"),
        MeshTransportKind::Overlay
    );
    assert_eq!(
        classify_endpoint_kind("http://100.114.101.2:8080"),
        MeshTransportKind::Overlay
    );
    assert_eq!(
        classify_endpoint_kind("webrtc://peer_abc123"),
        MeshTransportKind::WebRtcP2p
    );
    assert_eq!(
        classify_endpoint_kind("relay://relay.example.com:8443"),
        MeshTransportKind::BlindRelay
    );
}
