//! Integration test suite for WebSocket Real-time Telemetry, Session Heartbeats & Sync Event Hub (`FR-HOST-002`, `FR-HOST-003`, `FR-STR-002`, `FR-MED-007`, `FR-STM-007`, `FR-NET-007`, `NFR-SEC-001`, `NFR-SEC-003`, `ADR-011`).

use axum::http::{header, Request, StatusCode};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use tower::ServiceExt;
use umh_api::{
    build_router,
    ws::{
        ClientMessage, ScannerProgressPayload, ServerMessage, SystemTelemetryPayload,
        WsConnectionView, WsEvent,
    },
    AppState,
};
use umh_identity::AccountRole;
use umh_media::PlaybackState;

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
async fn test_ws_handshake_unauthenticated_then_auth() {
    let state = AppState::test_state();
    let (_account_id, token) =
        create_auth_token(&state, "alice", AccountRole::StandardUser, "alice_phone");

    let (addr, server) = spawn_test_server(state).await;
    let url = format!("ws://{addr}/api/v1/ws");

    let (mut ws_stream, _) = connect_async(&url).await.expect("connected to ws");

    // 1. Send Ping while unauthenticated -> expect Pong
    let ping = ClientMessage::Ping {
        nonce: Some("nonce_123".to_string()),
    };
    ws_stream
        .send(Message::Text(serde_json::to_string(&ping).unwrap().into()))
        .await
        .unwrap();

    let reply_msg = ws_stream.next().await.unwrap().unwrap();
    if let Message::Text(text) = reply_msg {
        let server_msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match server_msg {
            ServerMessage::Pong {
                nonce,
                timestamp_ms,
            } => {
                assert_eq!(nonce.as_deref(), Some("nonce_123"));
                assert!(timestamp_ms > 0);
            }
            other => panic!("Expected Pong, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    // 2. Send Authenticate frame with valid access token
    let auth = ClientMessage::Authenticate { token };
    ws_stream
        .send(Message::Text(serde_json::to_string(&auth).unwrap().into()))
        .await
        .unwrap();

    let reply_msg = ws_stream.next().await.unwrap().unwrap();
    if let Message::Text(text) = reply_msg {
        let server_msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match server_msg {
            ServerMessage::Authenticated {
                account_id,
                role,
                device_id,
            } => {
                assert_eq!(role, AccountRole::StandardUser);
                assert_eq!(device_id, "alice_phone");
                assert!(!account_id.is_empty());
            }
            other => panic!("Expected Authenticated, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    server.abort();
}

#[tokio::test]
async fn test_ws_handshake_query_token_auth() {
    let state = AppState::test_state();
    let (account_id, token) =
        create_auth_token(&state, "bob", AccountRole::StandardUser, "bob_tablet");

    let (addr, server) = spawn_test_server(state).await;
    let url = format!("ws://{addr}/api/v1/ws?token={token}");

    let (mut ws_stream, _) = connect_async(&url)
        .await
        .expect("connected with query token");

    // Initial message received on connect should immediately be Authenticated
    let first_msg = ws_stream.next().await.unwrap().unwrap();
    if let Message::Text(text) = first_msg {
        let server_msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match server_msg {
            ServerMessage::Authenticated {
                account_id: auth_acc,
                role,
                device_id,
            } => {
                assert_eq!(auth_acc, account_id);
                assert_eq!(role, AccountRole::StandardUser);
                assert_eq!(device_id, "bob_tablet");
            }
            other => panic!("Expected Authenticated, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    server.abort();
}

#[tokio::test]
async fn test_ws_topic_subscription_and_broadcast() {
    let state = AppState::test_state();
    let (_account_id, token) =
        create_auth_token(&state, "charlie", AccountRole::StandardUser, "charlie_pc");

    let (addr, server) = spawn_test_server(state.clone()).await;
    let url = format!("ws://{addr}/api/v1/ws?token={token}");

    let (mut ws_stream, _) = connect_async(&url).await.unwrap();

    // Consume Authenticated frame
    let _ = ws_stream.next().await.unwrap().unwrap();

    // 1. Subscribe to media:scanner topic
    let sub = ClientMessage::Subscribe {
        topics: vec!["media:scanner".to_string()],
    };
    ws_stream
        .send(Message::Text(serde_json::to_string(&sub).unwrap().into()))
        .await
        .unwrap();

    let sub_ack = ws_stream.next().await.unwrap().unwrap();
    if let Message::Text(text) = sub_ack {
        let msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match msg {
            ServerMessage::Subscribed { topics } => {
                assert_eq!(topics, vec!["media:scanner"]);
            }
            other => panic!("Expected Subscribed, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    // 2. Publish scanner progress event from backend
    let event = WsEvent::scanner_progress(ScannerProgressPayload {
        domain: "movies".to_string(),
        phase: "Indexing".to_string(),
        items_scanned: 42,
        total_items: 100,
        progress_pct: 42.0,
        current_path: Some("/media/movies/Inception.mkv".to_string()),
    });
    let receiver_count = state.ws_hub.publish(event);
    assert!(receiver_count >= 1);

    // 3. Client receives Event frame
    let event_frame = ws_stream.next().await.unwrap().unwrap();
    if let Message::Text(text) = event_frame {
        let msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match msg {
            ServerMessage::Event(ev) => {
                assert_eq!(ev.topic, "media:scanner");
                match ev.payload {
                    umh_api::ws::WsEventPayload::ScannerProgress(p) => {
                        assert_eq!(p.domain, "movies");
                        assert_eq!(p.items_scanned, 42);
                        assert_eq!(p.progress_pct, 42.0);
                    }
                    other => panic!("Expected ScannerProgress, got {other:?}"),
                }
            }
            other => panic!("Expected Event, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    // 4. Unsubscribe from topic
    let unsub = ClientMessage::Unsubscribe {
        topics: vec!["media:scanner".to_string()],
    };
    ws_stream
        .send(Message::Text(serde_json::to_string(&unsub).unwrap().into()))
        .await
        .unwrap();

    let unsub_ack = ws_stream.next().await.unwrap().unwrap();
    if let Message::Text(text) = unsub_ack {
        let msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match msg {
            ServerMessage::Unsubscribed { topics } => {
                assert_eq!(topics, vec!["media:scanner"]);
            }
            other => panic!("Expected Unsubscribed, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    server.abort();
}

#[tokio::test]
async fn test_ws_admin_topic_rbac_rejection() {
    let state = AppState::test_state();
    let (_user_id, user_token) =
        create_auth_token(&state, "dave_user", AccountRole::StandardUser, "dave_tv");
    let (_admin_id, admin_token) =
        create_auth_token(&state, "eva_admin", AccountRole::SuperAdmin, "eva_laptop");

    let (addr, server) = spawn_test_server(state.clone()).await;

    // 1. Standard user connects and attempts to subscribe to admin topic "system:telemetry"
    let user_url = format!("ws://{addr}/api/v1/ws?token={user_token}");
    let (mut user_ws, _) = connect_async(&user_url).await.unwrap();
    let _ = user_ws.next().await.unwrap().unwrap(); // Authenticated frame

    let sub_admin = ClientMessage::Subscribe {
        topics: vec!["system:telemetry".to_string()],
    };
    user_ws
        .send(Message::Text(
            serde_json::to_string(&sub_admin).unwrap().into(),
        ))
        .await
        .unwrap();

    // Standard user must receive INSUFFICIENT_PERMISSIONS error
    let err_frame = user_ws.next().await.unwrap().unwrap();
    if let Message::Text(text) = err_frame {
        let msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match msg {
            ServerMessage::Error { code, .. } => {
                assert_eq!(code, "INSUFFICIENT_PERMISSIONS");
            }
            other => panic!("Expected Error, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    // 2. Admin connects and subscribes to "system:telemetry" -> succeeds
    let admin_url = format!("ws://{addr}/api/v1/ws?token={admin_token}");
    let (mut admin_ws, _) = connect_async(&admin_url).await.unwrap();
    let _ = admin_ws.next().await.unwrap().unwrap(); // Authenticated frame

    admin_ws
        .send(Message::Text(
            serde_json::to_string(&sub_admin).unwrap().into(),
        ))
        .await
        .unwrap();

    let sub_ack = admin_ws.next().await.unwrap().unwrap();
    if let Message::Text(text) = sub_ack {
        let msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match msg {
            ServerMessage::Subscribed { topics } => {
                assert_eq!(topics, vec!["system:telemetry"]);
            }
            other => panic!("Expected Subscribed, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    // Broadcast system telemetry -> admin receives it
    let telem_event = WsEvent::system_telemetry(SystemTelemetryPayload {
        cpu_usage_pct: 15.5,
        memory_used_mb: 2048,
        memory_total_mb: 16384,
        active_streaming_sessions: 2,
        active_ws_connections: 2,
        uptime_secs: 3600,
    });
    state.ws_hub.publish(telem_event);

    let telem_frame = admin_ws.next().await.unwrap().unwrap();
    if let Message::Text(text) = telem_frame {
        let msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match msg {
            ServerMessage::Event(ev) => {
                assert_eq!(ev.topic, "system:telemetry");
            }
            other => panic!("Expected Event, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    server.abort();
}

#[tokio::test]
async fn test_ws_playback_heartbeat_sync() {
    let state = AppState::test_state();
    let (_account_id, token) =
        create_auth_token(&state, "frank", AccountRole::StandardUser, "frank_roku");

    let (addr, server) = spawn_test_server(state.clone()).await;
    let url = format!("ws://{addr}/api/v1/ws?token={token}");

    let (mut ws_stream, _) = connect_async(&url).await.unwrap();
    let _ = ws_stream.next().await.unwrap().unwrap(); // Authenticated frame

    // Client sends playback heartbeat frame
    let heartbeat = ClientMessage::PlaybackHeartbeat {
        session_id: "media_mov_456".to_string(),
        position_secs: 120.0,
        duration_secs: 600.0,
        is_paused: false,
    };
    ws_stream
        .send(Message::Text(
            serde_json::to_string(&heartbeat).unwrap().into(),
        ))
        .await
        .unwrap();

    // Small delay to allow async task to process heartbeat and write watch history
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Verify watch history state in backend
    let progress = state
        .watch_history
        .get_progress("default", "media_mov_456")
        .expect("progress recorded in state");
    assert_eq!(progress.position_secs, 120);
    assert_eq!(progress.duration_secs, 600);
    assert_eq!(progress.state, PlaybackState::InProgress);

    server.abort();
}

#[tokio::test]
async fn test_ws_instant_revocation_termination() {
    let state = AppState::test_state();
    let (account_id, token) =
        create_auth_token(&state, "grace", AccountRole::StandardUser, "grace_device");

    let (addr, server) = spawn_test_server(state.clone()).await;
    let url = format!("ws://{addr}/api/v1/ws?token={token}");

    let (mut ws_stream, _) = connect_async(&url).await.unwrap();
    let _ = ws_stream.next().await.unwrap().unwrap(); // Authenticated frame

    // Subscribe to sync:events
    let sub = ClientMessage::Subscribe {
        topics: vec!["sync:events".to_string()],
    };
    ws_stream
        .send(Message::Text(serde_json::to_string(&sub).unwrap().into()))
        .await
        .unwrap();
    let _ = ws_stream.next().await.unwrap().unwrap(); // Subscribed ack

    // Revoke the device in session_token_manager
    state
        .session_token_manager
        .revoke_device("grace_device")
        .expect("device revoked");

    // Publish an event on sync:events to trigger outbound event evaluation
    let sync_ev = WsEvent::sync_event(umh_api::ws::SyncEventPayload {
        root_id: "root_1".to_string(),
        path: "/docs/report.pdf".to_string(),
        change_type: "Created".to_string(),
        size_bytes: Some(1024),
        blake3_hex: None,
    });
    state.ws_hub.publish(sync_ev);

    // Client must receive TOKEN_REVOKED and connection must terminate
    let term_frame = ws_stream.next().await.unwrap().unwrap();
    if let Message::Text(text) = term_frame {
        let msg: ServerMessage = serde_json::from_str(&text).unwrap();
        match msg {
            ServerMessage::Error { code, .. } => {
                assert_eq!(code, "TOKEN_REVOKED");
            }
            other => panic!("Expected TOKEN_REVOKED error, got {other:?}"),
        }
    } else {
        panic!("Expected text frame");
    }

    // Verify stream terminates or receives close frame
    let next_opt = ws_stream.next().await;
    assert!(
        next_opt.is_none()
            || matches!(next_opt, Some(Ok(Message::Close(_))))
            || matches!(next_opt, Some(Err(_)))
    );

    // Verify unregister from active connections
    let conns = state.ws_hub.list_connections().await;
    assert!(!conns.iter().any(|c| c.account_id == account_id));

    server.abort();
}

#[tokio::test]
async fn test_ws_active_connections_admin_telemetry() {
    let state = AppState::test_state();
    let (_user_id, user_token) =
        create_auth_token(&state, "heidi", AccountRole::StandardUser, "heidi_phone");
    let (_admin_id, admin_token) = create_auth_token(
        &state,
        "ivan_admin",
        AccountRole::SuperAdmin,
        "ivan_workstation",
    );

    let (addr, server) = spawn_test_server(state.clone()).await;

    // Connect user client to WS
    let user_url = format!("ws://{addr}/api/v1/ws?token={user_token}");
    let (mut user_ws, _) = connect_async(&user_url).await.unwrap();
    let _ = user_ws.next().await.unwrap().unwrap(); // Authenticated frame

    // Connect admin client to WS
    let admin_ws_url = format!("ws://{addr}/api/v1/ws?token={admin_token}");
    let (mut admin_ws, _) = connect_async(&admin_ws_url).await.unwrap();
    let _ = admin_ws.next().await.unwrap().unwrap(); // Authenticated frame

    // 1. Standard user calls GET /api/v1/ws/connections -> 403 Forbidden
    let app = build_router(state.clone());
    let req = Request::builder()
        .uri("/api/v1/ws/connections")
        .header(header::AUTHORIZATION, format!("Bearer {user_token}"))
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 2. Admin calls GET /api/v1/ws/connections -> 200 OK with list of connections
    let req = Request::builder()
        .uri("/api/v1/ws/connections")
        .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
        .body(axum::body::Body::empty())
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let connections: Vec<WsConnectionView> = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(connections.len(), 2);
    assert!(connections.iter().any(|c| c.device_id == "heidi_phone"));
    assert!(connections
        .iter()
        .any(|c| c.device_id == "ivan_workstation"));

    server.abort();
}

#[tokio::test]
async fn test_ws_watch_progress_delta_per_profile_sync_and_isolation() {
    use umh_api::ws::WsEventPayload;

    let state = AppState::test_state();
    let (acc_a, _) = create_auth_token(&state, "alice_sync", AccountRole::StandardUser, "alice_tv");
    let (acc_b, token_b) =
        create_auth_token(&state, "bob_other", AccountRole::StandardUser, "bob_phone");
    let _ = acc_b;

    // Two distinct profiles under Alice plus another user Bob
    let token_a_tv = state
        .session_token_manager
        .create_session(
            &acc_a,
            Some("prof_alice".to_string()),
            "alice_tv",
            AccountRole::StandardUser,
        )
        .expect("alice tv session")
        .access_token;
    let token_a_web = state
        .session_token_manager
        .create_session(
            &acc_a,
            Some("prof_alice".to_string()),
            "alice_web",
            AccountRole::StandardUser,
        )
        .expect("alice web session")
        .access_token;
    let token_a_kid = state
        .session_token_manager
        .create_session(
            &acc_a,
            Some("prof_kid".to_string()),
            "alice_tablet",
            AccountRole::StandardUser,
        )
        .expect("kid session")
        .access_token;

    let (addr, server) = spawn_test_server(state.clone()).await;

    let connect_and_sub = |token: String| async move {
        let url = format!("ws://{addr}/api/v1/ws?token={token}");
        let (mut ws, _) = connect_async(&url).await.expect("ws connect");
        let _ = ws.next().await.expect("auth frame");
        let sub = ClientMessage::Subscribe {
            topics: vec!["watch_progress:*".to_string()],
        };
        ws.send(Message::Text(serde_json::to_string(&sub).unwrap().into()))
            .await
            .unwrap();
        let _ = ws.next().await.expect("sub ack");
        ws
    };

    let mut ws_a_tv = connect_and_sub(token_a_tv).await;
    let mut ws_a_web = connect_and_sub(token_a_web).await;
    let mut ws_a_kid = connect_and_sub(token_a_kid).await;
    let mut ws_bob = connect_and_sub(token_b).await;

    // 1. Alice updates progress on TV via WS heartbeat -> Alice Web receives WatchProgressDelta < 1s
    let hb = ClientMessage::PlaybackHeartbeat {
        session_id: "mov_dune_2".to_string(),
        position_secs: 420.0,
        duration_secs: 3600.0,
        is_paused: false,
    };
    ws_a_tv
        .send(Message::Text(serde_json::to_string(&hb).unwrap().into()))
        .await
        .unwrap();

    let delta_frame = tokio::time::timeout(Duration::from_millis(800), ws_a_web.next())
        .await
        .expect("WatchProgressDelta should arrive in <1s")
        .unwrap()
        .unwrap();
    let Message::Text(text) = delta_frame else {
        panic!("expected text frame");
    };
    let ServerMessage::Event(ev) = serde_json::from_str(&text).unwrap() else {
        panic!("expected Event frame");
    };
    assert_eq!(ev.topic, "watch_progress:prof_alice");
    match ev.payload {
        WsEventPayload::WatchProgressDelta(delta) => {
            assert_eq!(delta.profile_id, "prof_alice");
            assert_eq!(delta.media_id, "mov_dune_2");
            assert_eq!(delta.position_secs, 420);
            assert_eq!(delta.state, "InProgress");
            assert!(!delta.removed);
        }
        other => panic!("Expected WatchProgressDelta, got {other:?}"),
    }

    // Kid profile & Bob must NOT receive Alice's profile progress delta even though both subscribed to watch_progress:*
    assert!(
        tokio::time::timeout(Duration::from_millis(120), ws_a_kid.next())
            .await
            .is_err(),
        "Different profile must not receive watch_progress delta"
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(120), ws_bob.next())
            .await
            .is_err(),
        "Different account must not receive watch_progress delta"
    );

    // 2. REST delete_watch_progress tombstone also reaches Alice's Web WS session
    state
        .delete_watch_progress("prof_alice", "mov_dune_2")
        .await;
    let tombstone_frame = tokio::time::timeout(Duration::from_millis(800), ws_a_web.next())
        .await
        .expect("Tombstone WatchProgressDelta should arrive in <1s")
        .unwrap()
        .unwrap();
    if let Message::Text(t_text) = tombstone_frame {
        let ServerMessage::Event(t_ev) = serde_json::from_str(&t_text).unwrap() else {
            panic!("expected Event frame");
        };
        match t_ev.payload {
            WsEventPayload::WatchProgressDelta(delta) => {
                assert_eq!(delta.media_id, "mov_dune_2");
                assert_eq!(delta.state, "Unplayed");
                assert!(delta.removed);
            }
            other => panic!("Expected WatchProgressDelta tombstone, got {other:?}"),
        }
    } else {
        panic!("expected text frame");
    }

    server.abort();
}
