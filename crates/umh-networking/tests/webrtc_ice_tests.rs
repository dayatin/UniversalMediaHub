//! Unit & live UDP integration tests for WebRTC ICE/STUN/TURN signaling & probing
//! (`Subphase 2.1.2`, `GAP-03`).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::net::{TcpListener, UdpSocket};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_networking::{
    build_stun_binding_response, probe_stun_server, IceCandidate, IceCandidateType,
    IceServerConfig, MeshTransportKind, SignalingEnvelope, SignalingPayload, TransportCandidate,
    TransportManager, TransportManagerConfig, WebRtcMeshProber, STUN_MAGIC_COOKIE,
};

async fn spawn_local_stun_responder() -> SocketAddr {
    let sock = UdpSocket::bind("127.0.0.1:0")
        .await
        .expect("bind local stun");
    let addr = sock.local_addr().expect("stun local_addr");
    tokio::spawn(async move {
        let mut buf = [0u8; 256];
        while let Ok((n, peer)) = sock.recv_from(&mut buf).await {
            if n >= 20 && u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]) == STUN_MAGIC_COOKIE
            {
                let mut tx_id = [0u8; 12];
                tx_id.copy_from_slice(&buf[8..20]);
                let resp = build_stun_binding_response(tx_id, peer);
                let _ = sock.send_to(&resp, peer).await;
            }
        }
    });
    addr
}

#[test]
fn ice_server_config_validates_stun_turn_and_rejects_cloudflare_workers_as_turn_relay() {
    assert!(IceServerConfig::stun("stun:stun.l.google.com:19302")
        .validate()
        .is_ok());
    assert!(
        IceServerConfig::turn("turns:turn.example.com:5349", "umh", "s3cr3t")
            .validate()
            .is_ok()
    );

    // Cloudflare Workers / Pages hostnames must NEVER be accepted as STUN/TURN media relays
    let cf_worker = IceServerConfig::turn("turns:umh-discovery.example.workers.dev:443", "u", "p");
    let err = cf_worker.validate().expect_err("workers.dev must fail");
    assert!(err.to_string().contains("Cloudflare Workers/Pages"));

    // TURN without credentials must fail
    let missing_creds = IceServerConfig {
        urls: vec!["turn:turn.example.com:3478".to_string()],
        username: None,
        credential: None,
    };
    assert!(missing_creds.validate().is_err());
}

#[tokio::test]
async fn live_udp_rfc5389_stun_probe_discovers_reflexive_address_and_integrates_with_transport_manager(
) {
    let stun_addr = spawn_local_stun_responder().await;
    let stun_res = probe_stun_server(stun_addr, Duration::from_secs(2))
        .await
        .expect("live UDP STUN probe");
    assert_eq!(stun_res.server_addr, stun_addr);
    assert_eq!(
        stun_res.reflexive_addr.ip(),
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    );

    // Closed LAN port + live STUN + live Relay => TransportManager selects Tier 3 WebRtcP2p
    let closed_lan = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind temp lan");
    let closed_lan_addr = closed_lan.local_addr().expect("closed lan addr");
    drop(closed_lan);

    let relay_listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock relay");
    let relay_addr = relay_listener.local_addr().expect("relay addr");
    let relay_task = tokio::spawn(async move {
        let _ = relay_listener.accept().await;
    });

    let prober = WebRtcMeshProber::new(vec![stun_addr]);
    let mgr = TransportManager::with_prober(TransportManagerConfig::default(), prober);
    let sel = mgr
        .select_best_candidate(&[
            TransportCandidate::lan(closed_lan_addr),
            TransportCandidate::webrtc_p2p("webrtc://peer_laptop_1"),
            TransportCandidate::blind_relay(relay_addr.to_string(), Some(relay_addr)),
        ])
        .await
        .expect("select WebRTC P2P");
    let _ = relay_task.await;

    assert_eq!(sel.selected.kind, MeshTransportKind::WebRtcP2p);
    assert!(!sel.diagnostics.fallback_used);
}

#[test]
fn signed_webrtc_signaling_envelope_verifies_and_detects_tampering() {
    let sender = DeviceIdentityKeypair::generate();
    let mut env = SignalingEnvelope::build_signed(
        &sender,
        "peer_target_device_id",
        "sess_webrtc_01",
        1_760_000_000,
        SignalingPayload::SdpOffer {
            sdp: "v=0\r\no=- 123 2 IN IP4 127.0.0.1\r\n".to_string(),
            candidates: vec![IceCandidate {
                foundation: "1".to_string(),
                priority: 2_122_260_223,
                address: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
                port: 54321,
                candidate_type: IceCandidateType::Host,
            }],
        },
    )
    .expect("build signed envelope");

    assert!(env.verify().is_ok());

    // Tampering with session_id must fail Ed25519 signature verification
    env.session_id = "sess_tampered".to_string();
    assert!(env.verify().is_err());
}
