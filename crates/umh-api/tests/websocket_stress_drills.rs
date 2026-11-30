//! Real-Time Event Bus & WebSocket Broadcast Stress Drills.
//!
//! Governed by: FR-HOST-002, FR-HOST-003, NFR-PERF-001, NFR-REL-001, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use futures_util::{SinkExt, StreamExt};
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use umh_api::{
    build_router,
    ws::{ClientMessage, ScannerProgressPayload, ServerMessage, SystemTelemetryPayload, WsEvent},
    AppState,
};
use umh_identity::AccountRole;

async fn spawn_test_server(state: AppState) -> (SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = build_router(state);

    let handle = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    (addr, handle)
}

fn create_auth_token(
    state: &AppState,
    username: &str,
    role: AccountRole,
    device_id: &str,
) -> (String, String) {
    let acc = state
        .account_manager
        .create_account(username, "SuperSecurePass123!", role)
        .expect("account created");

    let pair = state
        .session_token_manager
        .create_session(&acc.id, None, device_id, role)
        .expect("session created");

    (acc.id, pair.access_token)
}

#[tokio::test]
async fn drill_1_concurrent_subscribers_broadcast_burst() {
    let state = AppState::test_state();
    let (_acc_id, token) =
        create_auth_token(&state, "stress_admin", AccountRole::SuperAdmin, "dev_admin");

    let (addr, _server) = spawn_test_server(state.clone()).await;
    let url = format!("ws://{addr}/api/v1/ws");

    // Spawn 5 concurrent authenticated WebSocket client subscribers
    let num_clients = 5;
    let mut client_streams = Vec::new();

    for i in 0..num_clients {
        let (mut stream, _) = connect_async(&url).await.expect("Client connects");

        // Authenticate
        let auth_req = ClientMessage::Authenticate {
            token: token.clone(),
        };
        stream
            .send(Message::Text(
                serde_json::to_string(&auth_req).unwrap().into(),
            ))
            .await
            .unwrap();

        // Read Authenticated confirmation
        let resp = stream.next().await.unwrap().unwrap();
        if let Message::Text(txt) = resp {
            let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
            assert!(matches!(msg, ServerMessage::Authenticated { .. }));
        }

        // Subscribe to media:scanner topic
        let sub_req = ClientMessage::Subscribe {
            topics: vec!["media:scanner".to_string()],
        };
        stream
            .send(Message::Text(
                serde_json::to_string(&sub_req).unwrap().into(),
            ))
            .await
            .unwrap();

        let sub_resp = stream.next().await.unwrap().unwrap();
        if let Message::Text(txt) = sub_resp {
            let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
            assert!(matches!(msg, ServerMessage::Subscribed { .. }));
        }

        client_streams.push((i, stream));
    }

    // Broadcast a burst of 10 events through the hub
    for seq in 1..=10 {
        let event = WsEvent::scanner_progress(ScannerProgressPayload {
            domain: "movies".to_string(),
            phase: "Indexing".to_string(),
            items_scanned: seq * 10,
            total_items: 100,
            progress_pct: seq as f64 * 10.0,
            current_path: Some(format!("/media/movie_{seq}.mp4")),
        });
        state.ws_hub.publish(event);
    }

    // Verify all clients receive the broadcasted events
    for (i, stream) in client_streams.iter_mut() {
        let mut received = 0;
        let timeout = tokio::time::sleep(Duration::from_millis(1500));
        tokio::pin!(timeout);

        loop {
            tokio::select! {
                Some(Ok(Message::Text(txt))) = stream.next() => {
                    let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
                    if let ServerMessage::Event(event) = msg {
                        if event.topic == "media:scanner" {
                            received += 1;
                            if received == 10 {
                                break;
                            }
                        }
                    }
                }
                _ = &mut timeout => {
                    break;
                }
            }
        }
        assert!(
            received >= 8,
            "Client {i} received {received}/10 events before timeout"
        );
    }
}

#[tokio::test]
async fn drill_2_rapid_heartbeat_ping_pong_flood() {
    let state = AppState::test_state();
    let (addr, _server) = spawn_test_server(state).await;
    let url = format!("ws://{addr}/api/v1/ws");

    let (mut stream, _) = connect_async(&url).await.expect("Connect to WS");

    // Flood 20 rapid ping frames with sequential nonces
    for nonce in 1..=20 {
        let ping = ClientMessage::Ping {
            nonce: Some(format!("flood_{nonce}")),
        };
        stream
            .send(Message::Text(serde_json::to_string(&ping).unwrap().into()))
            .await
            .unwrap();

        let resp = stream.next().await.unwrap().unwrap();
        if let Message::Text(txt) = resp {
            let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
            match msg {
                ServerMessage::Pong {
                    nonce: resp_nonce, ..
                } => {
                    assert_eq!(resp_nonce, Some(format!("flood_{nonce}")));
                }
                other => panic!("Expected Pong, got {other:?}"),
            }
        }
    }
}

#[tokio::test]
async fn drill_3_graceful_disconnect_and_reconnection_recovery() {
    let state = AppState::test_state();
    let (_acc_id, token) =
        create_auth_token(&state, "reconnect_user", AccountRole::StandardUser, "phone");

    let (addr, _server) = spawn_test_server(state.clone()).await;
    let url = format!("ws://{addr}/api/v1/ws");

    // Session 1: Connect and authenticate
    {
        let (mut stream, _) = connect_async(&url).await.unwrap();
        let auth = ClientMessage::Authenticate {
            token: token.clone(),
        };
        stream
            .send(Message::Text(serde_json::to_string(&auth).unwrap().into()))
            .await
            .unwrap();
        let _ = stream.next().await.unwrap().unwrap();
        // Disconnect by dropping stream
    }

    // Small delay to allow hub cleanup
    tokio::time::sleep(Duration::from_millis(50)).await;

    // Session 2: Reconnect cleanly
    let (mut stream2, _) = connect_async(&url).await.unwrap();
    let auth2 = ClientMessage::Authenticate {
        token: token.clone(),
    };
    stream2
        .send(Message::Text(serde_json::to_string(&auth2).unwrap().into()))
        .await
        .unwrap();

    let resp = stream2.next().await.unwrap().unwrap();
    if let Message::Text(txt) = resp {
        let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
        assert!(matches!(msg, ServerMessage::Authenticated { .. }));
    }
}

#[tokio::test]
async fn drill_4_malformed_frame_rejection_without_process_crash() {
    let state = AppState::test_state();
    let (addr, _server) = spawn_test_server(state).await;
    let url = format!("ws://{addr}/api/v1/ws");

    let (mut stream, _) = connect_async(&url).await.unwrap();

    // 1. Send invalid non-JSON payload
    stream
        .send(Message::Text("NOT_A_VALID_JSON_STRING".into()))
        .await
        .unwrap();

    let resp = stream.next().await.unwrap().unwrap();
    if let Message::Text(txt) = resp {
        let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
        match msg {
            ServerMessage::Error { code, .. } => {
                assert_eq!(code, "MALFORMED_MESSAGE");
            }
            other => panic!("Expected Error message, got {other:?}"),
        }
    }

    // 2. Verify server remains healthy and responds to normal ping after bad frame
    let ping = ClientMessage::Ping {
        nonce: Some("recovery_check".to_string()),
    };
    stream
        .send(Message::Text(serde_json::to_string(&ping).unwrap().into()))
        .await
        .unwrap();

    let resp2 = stream.next().await.unwrap().unwrap();
    if let Message::Text(txt) = resp2 {
        let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
        assert!(matches!(msg, ServerMessage::Pong { .. }));
    }
}

#[tokio::test]
async fn drill_5_topic_pattern_filtering_and_rbac_isolation() {
    let state = AppState::test_state();
    let (_guest_id, guest_token) =
        create_auth_token(&state, "guest_user", AccountRole::GuestUser, "guest_tablet");

    let (addr, _server) = spawn_test_server(state.clone()).await;
    let url = format!("ws://{addr}/api/v1/ws");

    let (mut stream, _) = connect_async(&url).await.unwrap();

    // 1. Authenticate as Guest
    stream
        .send(Message::Text(
            serde_json::to_string(&ClientMessage::Authenticate { token: guest_token })
                .unwrap()
                .into(),
        ))
        .await
        .unwrap();

    let _auth_ack = stream.next().await.unwrap().unwrap();

    // 2. Attempt to subscribe to admin topic "system:telemetry" -> should receive INSUFFICIENT_PERMISSIONS error
    stream
        .send(Message::Text(
            serde_json::to_string(&ClientMessage::Subscribe {
                topics: vec!["system:telemetry".to_string()],
            })
            .unwrap()
            .into(),
        ))
        .await
        .unwrap();

    let err_resp = stream.next().await.unwrap().unwrap();
    if let Message::Text(txt) = err_resp {
        let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
        match msg {
            ServerMessage::Error { code, .. } => {
                assert_eq!(code, "INSUFFICIENT_PERMISSIONS");
            }
            other => panic!("Expected INSUFFICIENT_PERMISSIONS error, got {other:?}"),
        }
    }

    // Server sends empty Subscribed acknowledgment for remaining requested topics
    let empty_sub_resp = stream.next().await.unwrap().unwrap();
    if let Message::Text(txt) = empty_sub_resp {
        let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
        match msg {
            ServerMessage::Subscribed { topics } => {
                assert!(topics.is_empty(), "Expected empty granted topics list");
            }
            other => panic!("Expected empty Subscribed acknowledgment, got {other:?}"),
        }
    }

    // 3. Subscribe to public/user topic "media:scanner" -> should succeed
    stream
        .send(Message::Text(
            serde_json::to_string(&ClientMessage::Subscribe {
                topics: vec!["media:scanner".to_string()],
            })
            .unwrap()
            .into(),
        ))
        .await
        .unwrap();

    let sub_ack = stream.next().await.unwrap().unwrap();
    if let Message::Text(txt) = sub_ack {
        let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
        assert!(matches!(msg, ServerMessage::Subscribed { .. }));
    }

    // 4. Publish telemetry (admin) and scanner (public) events
    state
        .ws_hub
        .publish(WsEvent::system_telemetry(SystemTelemetryPayload {
            cpu_usage_pct: 12.5,
            memory_used_mb: 256,
            memory_total_mb: 16384,
            active_streaming_sessions: 1,
            active_ws_connections: 1,
            uptime_secs: 3600,
        }));

    state
        .ws_hub
        .publish(WsEvent::scanner_progress(ScannerProgressPayload {
            domain: "music".to_string(),
            phase: "Idle".to_string(),
            items_scanned: 50,
            total_items: 50,
            progress_pct: 100.0,
            current_path: None,
        }));

    // Guest should ONLY receive the media:scanner event
    let event_msg = stream.next().await.unwrap().unwrap();
    if let Message::Text(txt) = event_msg {
        let msg: ServerMessage = serde_json::from_str(&txt).unwrap();
        if let ServerMessage::Event(event) = msg {
            assert_eq!(event.topic, "media:scanner");
        } else {
            panic!("Expected Event message, got {msg:?}");
        }
    }
}
