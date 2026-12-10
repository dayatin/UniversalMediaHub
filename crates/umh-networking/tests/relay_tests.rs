//! Comprehensive integration tests for self-hosted encrypted relay protocol and zero-knowledge forwarding.
//!
//! Governed by: ADR-005, FR-NET-005, FR-NET-007, NFR-RES-001, NFR-SEC-002, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::oneshot;
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_networking::relay::{
    RelayAdmissionTicket, RelayBridge, RelayConfig, RelayNonceCache, RelayServer,
    RelaySessionManager, RELAY_BUFFER_SIZE_PER_DIRECTION,
};
use umh_networking::NetworkError;

#[test]
fn test_ticket_canonical_bytes_determinism() {
    let ticket1 = RelayAdmissionTicket {
        ticket_id: [0x11; 16],
        hub_id: [0x22; 32],
        client_fingerprint: [0x33; 32],
        target_node_id: [0x44; 32],
        max_bandwidth_kbps: 50_000,
        max_duration_sec: 7200,
        expires_at: 1_770_123_456,
        signature: [0u8; 64],
    };

    let ticket2 = ticket1.clone();
    assert_eq!(
        ticket1.canonical_sign_bytes(),
        ticket2.canonical_sign_bytes()
    );
}

#[test]
fn test_ticket_signing_and_verification() {
    let hub_key = DeviceIdentityKeypair::generate();
    let client_key = DeviceIdentityKeypair::generate();
    let host_key = DeviceIdentityKeypair::generate();

    let current_epoch = 1_770_000_000;
    let mut ticket = RelayAdmissionTicket {
        ticket_id: [0xAA; 16],
        hub_id: hub_key.signing_public(),
        client_fingerprint: client_key.signing_public(),
        target_node_id: host_key.signing_public(),
        max_bandwidth_kbps: 25_000,
        max_duration_sec: 14_400,
        expires_at: current_epoch + 600,
        signature: [0u8; 64],
    };

    ticket.sign_with_hub_key(&hub_key);

    // Valid ticket passes
    assert!(ticket.verify(current_epoch).is_ok());

    // Expired ticket fails
    assert!(ticket.verify(current_epoch + 601).is_err());

    // Tampered payload fails Ed25519 verification
    let mut tampered = ticket.clone();
    tampered.max_bandwidth_kbps = 100_000;
    assert!(tampered.verify(current_epoch).is_err());

    // Wrong hub ID fails verification
    let mut wrong_hub = ticket.clone();
    wrong_hub.hub_id = [0xFF; 32];
    assert!(wrong_hub.verify(current_epoch).is_err());
}

#[test]
fn test_nonce_cache_replay_attack_prevention() {
    let mut cache = RelayNonceCache::new();
    let current_epoch = 1_770_000_000;

    let ticket = RelayAdmissionTicket {
        ticket_id: [0x77; 16],
        hub_id: [0x01; 32],
        client_fingerprint: [0x02; 32],
        target_node_id: [0x03; 32],
        max_bandwidth_kbps: 10_000,
        max_duration_sec: 3600,
        expires_at: current_epoch + 300,
        signature: [0u8; 64],
    };

    // First presentation succeeds
    assert!(cache.check_and_record(&ticket, current_epoch).is_ok());
    assert_eq!(cache.len(), 1);
    assert!(!cache.is_empty());

    // Second presentation with same ticket_id is rejected as replay attack
    let err = cache.check_and_record(&ticket, current_epoch).unwrap_err();
    assert!(matches!(err, NetworkError::RelayTicketReplayed));

    // Prune before expiration retains entry
    cache.prune(current_epoch + 100);
    assert_eq!(cache.len(), 1);

    // Prune after expiration removes entry
    cache.prune(current_epoch + 301);
    assert_eq!(cache.len(), 0);
    assert!(cache.is_empty());
}

#[test]
fn test_relay_session_manager_capacity_limits() {
    let hub_key = DeviceIdentityKeypair::generate();
    let current_epoch = 1_770_000_000;

    let mut session_mgr = RelaySessionManager::new(2); // Max 2 concurrent streams
    assert_eq!(session_mgr.max_streams(), 2);
    assert_eq!(session_mgr.active_streams(), 0);

    let create_ticket = |id: u8| {
        let mut t = RelayAdmissionTicket {
            ticket_id: [id; 16],
            hub_id: hub_key.signing_public(),
            client_fingerprint: [0x02; 32],
            target_node_id: [0x03; 32],
            max_bandwidth_kbps: 10_000,
            max_duration_sec: 3600,
            expires_at: current_epoch + 300,
            signature: [0u8; 64],
        };
        t.sign_with_hub_key(&hub_key);
        t
    };

    let ticket1 = create_ticket(1);
    let ticket2 = create_ticket(2);
    let ticket3 = create_ticket(3);

    // Validate and acquire slot 1
    assert!(session_mgr.validate_ticket(&ticket1, current_epoch).is_ok());
    assert!(session_mgr.acquire_stream_slot().is_ok());
    assert_eq!(session_mgr.active_streams(), 1);

    // Validate and acquire slot 2
    assert!(session_mgr.validate_ticket(&ticket2, current_epoch).is_ok());
    assert!(session_mgr.acquire_stream_slot().is_ok());
    assert_eq!(session_mgr.active_streams(), 2);

    // Slot 3 exceeds capacity
    let cap_err = session_mgr
        .validate_ticket(&ticket3, current_epoch)
        .unwrap_err();
    assert!(matches!(cap_err, NetworkError::RelayCapacityExceeded));

    let slot_err = session_mgr.acquire_stream_slot().unwrap_err();
    assert!(matches!(slot_err, NetworkError::RelayCapacityExceeded));

    // Release slot 1
    session_mgr.release_stream_slot();
    assert_eq!(session_mgr.active_streams(), 1);

    // Slot 3 now succeeds validation and acquisition
    assert!(session_mgr.validate_ticket(&ticket3, current_epoch).is_ok());
    assert!(session_mgr.acquire_stream_slot().is_ok());
    assert_eq!(session_mgr.active_streams(), 2);

    // Release both slots
    session_mgr.release_stream_slot();
    session_mgr.release_stream_slot();
    assert_eq!(session_mgr.active_streams(), 0);
}

#[tokio::test]
async fn test_relay_bridge_bidirectional_concurrent_streaming() {
    let (mut client_stream, mut relay_client_side) = tokio::io::duplex(256 * 1024);
    let (mut relay_host_side, mut host_stream) = tokio::io::duplex(256 * 1024);

    let bridge = RelayBridge::new(RELAY_BUFFER_SIZE_PER_DIRECTION);

    // Spawn relay bridge forwarding task
    let bridge_handle = tokio::spawn(async move {
        bridge
            .forward_streams(&mut relay_client_side, &mut relay_host_side)
            .await
    });

    let client_payload = [0xCA, 0xFE, 0xBA, 0xBE].repeat(2048); // 8 KB
    let host_payload = [0xBE, 0xEF, 0xFE, 0xED].repeat(4096); // 16 KB

    let client_payload_clone = client_payload.clone();
    let host_payload_clone = host_payload.clone();

    // Client task: send client_payload, read host response
    let client_handle = tokio::spawn(async move {
        client_stream
            .write_all(&client_payload_clone)
            .await
            .unwrap();
        client_stream.shutdown().await.unwrap();

        let mut received = Vec::new();
        client_stream.read_to_end(&mut received).await.unwrap();
        received
    });

    // Host task: read client request, send host response
    let host_handle = tokio::spawn(async move {
        let mut received = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = host_stream.read(&mut buf).await.unwrap();
            if n == 0 {
                break;
            }
            received.extend_from_slice(&buf[..n]);
        }

        host_stream.write_all(&host_payload_clone).await.unwrap();
        host_stream.shutdown().await.unwrap();
        received
    });

    let (client_recv, host_recv) = tokio::join!(client_handle, host_handle);
    let host_received_from_client = host_recv.unwrap();
    let client_received_from_host = client_recv.unwrap();

    assert_eq!(host_received_from_client.len(), 8192);
    assert_eq!(host_received_from_client, client_payload);

    assert_eq!(client_received_from_host.len(), 16384);
    assert_eq!(client_received_from_host, host_payload);

    let metrics = bridge_handle.await.unwrap().unwrap();
    assert_eq!(metrics.bytes_client_to_host, 8192);
    assert_eq!(metrics.bytes_host_to_client, 16384);
    assert!(metrics.elapsed > Duration::from_micros(1));
}

#[tokio::test]
async fn test_relay_server_bridge_client_and_host() {
    let config = RelayConfig {
        bind_addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
        control_port: 0,
        data_port: 0,
        max_streams: 5,
        buffer_size_kb: 256,
    };

    let server = RelayServer::new(config);

    let (mut client_stream, mut relay_client_side) = tokio::io::duplex(256 * 1024);
    let (mut relay_host_side, mut host_stream) = tokio::io::duplex(256 * 1024);

    let server_handle = {
        let server_clone = RelayServer::new(server.config().clone());
        tokio::spawn(async move {
            server_clone
                .bridge_client_and_host(&mut relay_client_side, &mut relay_host_side)
                .await
        })
    };

    let data = b"UMH-ENCRYPTED-PAYLOAD-STREAM-TEST";

    let writer = tokio::spawn(async move {
        client_stream.write_all(data).await.unwrap();
        client_stream.shutdown().await.unwrap();
    });

    let reader = tokio::spawn(async move {
        let mut buf = Vec::new();
        host_stream.read_to_end(&mut buf).await.unwrap();
        host_stream.shutdown().await.unwrap();
        buf
    });

    let (_, read_res, bridge_res) = tokio::join!(writer, reader, server_handle);
    assert_eq!(read_res.unwrap(), data);
    let metrics = bridge_res.unwrap().unwrap();
    assert_eq!(metrics.bytes_client_to_host, data.len() as u64);
}

#[tokio::test]
async fn test_relay_server_listener_lifecycle_and_shutdown() {
    // Bind to available ephemeral ports on localhost
    let listener_c = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let control_port = listener_c.local_addr().unwrap().port();
    drop(listener_c);

    let listener_d = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let data_port = listener_d.local_addr().unwrap().port();
    drop(listener_d);

    let config = RelayConfig {
        bind_addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
        control_port,
        data_port,
        max_streams: 10,
        buffer_size_kb: 256,
    };

    let server = RelayServer::new(config);
    let (shutdown_tx, shutdown_rx) = oneshot::channel();

    let server_task = tokio::spawn(async move {
        server
            .run_with_signal(async move {
                shutdown_rx.await.ok();
            })
            .await
    });

    // Allow listeners to bind
    tokio::time::sleep(Duration::from_millis(50)).await;

    // Connect to control port
    let control_stream = tokio::net::TcpStream::connect(SocketAddr::new(
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        control_port,
    ))
    .await;
    assert!(control_stream.is_ok());

    // Connect to data port
    let data_stream =
        tokio::net::TcpStream::connect(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), data_port))
            .await;
    assert!(data_stream.is_ok());

    // Trigger graceful shutdown
    shutdown_tx.send(()).unwrap();

    let run_res = server_task.await.unwrap();
    assert!(run_res.is_ok());
}

#[tokio::test]
async fn test_live_host_relay_dialer_e2e_encrypted_with_zero_plaintext_at_relay() {
    use std::sync::Arc;
    use umh_networking::relay::{
        dial_client_via_blind_relay, resolve_relay_addrs, run_host_relay_dialer,
        HostRelayTunnelTelemetry,
    };

    let c_bind = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let control_port = c_bind.local_addr().unwrap().port();
    drop(c_bind);
    let d_bind = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let data_port = d_bind.local_addr().unwrap().port();
    drop(d_bind);

    let config = RelayConfig {
        bind_addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
        control_port,
        data_port,
        max_streams: 16,
        buffer_size_kb: 256,
    };
    let server = RelayServer::new(config);
    let (relay_sd_tx, relay_sd_rx) = oneshot::channel();
    let server_task = tokio::spawn(async move {
        server
            .run_with_signal(async move {
                relay_sd_rx.await.ok();
            })
            .await
    });

    // Spin up a local echo backend simulating uMH Host HTTP service on 127.0.0.1
    let app_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_app_addr = app_listener.local_addr().unwrap();
    let app_task = tokio::spawn(async move {
        if let Ok((mut sock, _)) = app_listener.accept().await {
            let mut buf = vec![0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap();
            let req_text = String::from_utf8_lossy(&buf[..n]);
            assert!(req_text.contains("TOP_SECRET_BEARER_TOKEN_987654"));
            sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 21\r\n\r\nTOP_SECRET_SYNC_REPLY")
                .await
                .unwrap();
        }
    });

    let host_kp = Arc::new(DeviceIdentityKeypair::generate());
    let client_kp = DeviceIdentityKeypair::generate();
    let telemetry = HostRelayTunnelTelemetry::new();
    let relay_url = format!("umh-relay://127.0.0.1:{control_port}?data_port={data_port}");
    let (ctrl_addr, real_data_addr) = resolve_relay_addrs(&relay_url, None).await.unwrap();

    let (dial_sd_tx, dial_sd_rx) = oneshot::channel();
    let dial_tel = Arc::clone(&telemetry);
    let dial_kp = Arc::clone(&host_kp);
    let dialer_task = tokio::spawn(async move {
        run_host_relay_dialer(
            ctrl_addr,
            real_data_addr,
            local_app_addr,
            dial_kp,
            dial_tel,
            async move {
                dial_sd_rx.await.ok();
            },
        )
        .await;
    });

    // Wait for host outbound registration
    for _ in 0..40 {
        if telemetry
            .connected
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(
        telemetry
            .connected
            .load(std::sync::atomic::Ordering::Relaxed),
        "Host failed to register outbound on relay"
    );

    // Put a raw TCP wire-capture proxy in front of relay data_port to prove relay/wire sees zero plaintext
    let spy_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let spy_addr = spy_listener.local_addr().unwrap();
    let captured_wire = Arc::new(tokio::sync::Mutex::new(Vec::<u8>::new()));
    let cap_clone = Arc::clone(&captured_wire);
    let spy_task = tokio::spawn(async move {
        let (mut inbound, _) = spy_listener.accept().await.unwrap();
        let mut outbound = tokio::net::TcpStream::connect(real_data_addr)
            .await
            .unwrap();
        let (mut ir, mut iw) = inbound.split();
        let (mut or, mut ow) = outbound.split();
        let cap_up = Arc::clone(&cap_clone);
        let cap_dn = Arc::clone(&cap_clone);
        let up = async {
            let mut b = [0u8; 4096];
            loop {
                let n = ir.read(&mut b).await.unwrap();
                if n == 0 {
                    let _ = ow.shutdown().await;
                    break;
                }
                cap_up.lock().await.extend_from_slice(&b[..n]);
                ow.write_all(&b[..n]).await.unwrap();
            }
        };
        let dn = async {
            let mut b = [0u8; 4096];
            loop {
                let n = or.read(&mut b).await.unwrap();
                if n == 0 {
                    let _ = iw.shutdown().await;
                    break;
                }
                cap_dn.lock().await.extend_from_slice(&b[..n]);
                iw.write_all(&b[..n]).await.unwrap();
            }
        };
        tokio::join!(up, dn);
    });

    let now_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut ticket = RelayAdmissionTicket {
        ticket_id: [0x55; 16],
        hub_id: host_kp.signing_public(),
        client_fingerprint: client_kp.signing_public(),
        target_node_id: host_kp.signing_public(),
        max_bandwidth_kbps: 25_000,
        max_duration_sec: 3600,
        expires_at: now_epoch + 300,
        signature: [0u8; 64],
    };
    ticket.sign_with_hub_key(&host_kp);

    let mut tunnel = dial_client_via_blind_relay(
        spy_addr,
        ticket.clone(),
        &client_kp,
        Some(host_kp.signing_public()),
    )
    .await
    .expect("Client should connect E2E encrypted through blind relay");

    let secret_req = b"GET /api/v1/sync/manifest HTTP/1.1\r\nAuthorization: Bearer TOP_SECRET_BEARER_TOKEN_987654\r\n\r\n";
    tunnel.write_all(secret_req).await.unwrap();
    tunnel.flush().await.unwrap();

    let mut resp_buf = [0u8; 64];
    let n = tunnel.read(&mut resp_buf).await.unwrap();
    let resp_str = String::from_utf8_lossy(&resp_buf[..n]);
    assert!(
        resp_str.contains("TOP_SECRET_SYNC_REPLY"),
        "got: {resp_str}"
    );
    drop(tunnel);

    app_task.await.unwrap();
    let _ = spy_task.await;

    // Verify wire/relay saw zero plaintext secrets
    let wire_bytes = captured_wire.lock().await;
    assert!(!wire_bytes.is_empty());
    let wire_str = String::from_utf8_lossy(&wire_bytes);
    assert!(
        !wire_str.contains("TOP_SECRET_BEARER_TOKEN_987654"),
        "Relay/wire leaked bearer token in plaintext!"
    );
    assert!(
        !wire_str.contains("TOP_SECRET_SYNC_REPLY"),
        "Relay/wire leaked response body in plaintext!"
    );
    assert!(
        !wire_str.contains("/api/v1/sync/manifest"),
        "Relay/wire leaked HTTP path in plaintext!"
    );

    // Replay of same ticket must be rejected by relay nonce cache
    let replay_res = dial_client_via_blind_relay(
        real_data_addr,
        ticket,
        &client_kp,
        Some(host_kp.signing_public()),
    )
    .await;
    assert!(replay_res.is_err(), "Replayed relay ticket must fail");

    let _ = dial_sd_tx.send(());
    let _ = relay_sd_tx.send(());
    let _ = dialer_task.await;
    let _ = server_task.await;
}
