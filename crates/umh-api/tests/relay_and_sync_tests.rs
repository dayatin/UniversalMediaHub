//! Live integration tests for `umh-relay` outbound encrypted tunnels (`Subphase 5.2.2`)
//! and BLAKE3 chunk-delta cross-device folder sync (`/api/v1/sync/manifest` + `/api/v1/sync/delta`).

#![forbid(unsafe_code)]

use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::oneshot;
use tower::ServiceExt;
use umh_api::{build_router, ApiServerConfig, AppState, NodeRole};
use umh_core::sync::DEFAULT_SYNC_CHUNK_SIZE;
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_networking::relay::{
    resolve_relay_addrs, run_host_relay_dialer, RelayAdmissionTicket, RelayConfig, RelayServer,
};
use umh_sdk::client::UmhClient;
use umh_sdk::sync_engine::{run_folder_sync, SyncDirection, SyncRunConfig};
use umh_storage::db::SqliteDb;

async fn spawn_api_server(
    tmp: &std::path::Path,
    seed: [u8; 32],
    role: NodeRole,
) -> (AppState, SocketAddr, oneshot::Sender<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let cfg = ApiServerConfig {
        bind_addr: addr.to_string(),
        node_role: role,
        ..Default::default()
    };
    let db = SqliteDb::open_and_migrate(&tmp.join("umh.db"))
        .await
        .unwrap();
    let kp = DeviceIdentityKeypair::from_seed(&seed);
    let state = AppState::new(cfg, kp, Some(db));
    state.hydrate_identity_from_db().await.unwrap();

    let app =
        build_router(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            })
            .await;
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    (state, addr, shutdown_tx)
}

async fn oneshot_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let body_obj = match body {
        Some(v) => {
            b = b.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = app
        .clone()
        .oneshot(b.body(body_obj).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json_val = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}))
    };
    (status, json_val)
}

async fn bootstrap_admin(app: &axum::Router, state: &AppState) -> String {
    let tok = state.bootstrap_manager.get_token().unwrap();
    let (st, _) = oneshot_json(
        app,
        Method::POST,
        "/api/v1/auth/bootstrap",
        None,
        Some(json!({
            "token": tok,
            "username": "syncadmin",
            "password": "SyncPassword!2026",
            "profile_name": "SyncAdmin"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st_l, body) = oneshot_json(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "syncadmin",
            "password": "SyncPassword!2026"
        })),
    )
    .await;
    assert_eq!(st_l, StatusCode::OK);
    body["access_token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn test_live_umh_relay_outbound_dialer_serves_e2e_encrypted_folder_sync() {
    let tmp = std::env::temp_dir().join(format!("umh_522_relay_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let hub_db_dir = tmp.join("hub_db");
    let hub_vault_dir = tmp.join("hub_vault");
    let cli_local_dir = tmp.join("cli_local");
    fs::create_dir_all(&hub_db_dir).unwrap();
    fs::create_dir_all(&hub_vault_dir).unwrap();
    fs::create_dir_all(&cli_local_dir).unwrap();

    // Seed secret file content that must NEVER appear in plaintext across relay wire
    let secret_payload = "TOP_SECRET_FINANCIAL_LEDGER_ALPHA_2026\n".repeat(32);
    fs::write(cli_local_dir.join("SecretLedger.txt"), &secret_payload).unwrap();

    // 1. Spin up live RelayServer on localhost ephemeral ports
    let c_bind = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ctrl_port = c_bind.local_addr().unwrap().port();
    drop(c_bind);
    let d_bind = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let data_port = d_bind.local_addr().unwrap().port();
    drop(d_bind);

    let relay_srv = RelayServer::new(RelayConfig {
        bind_addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
        control_port: ctrl_port,
        data_port,
        max_streams: 32,
        buffer_size_kb: 256,
    });
    let (relay_sd_tx, relay_sd_rx) = oneshot::channel();
    let relay_task = tokio::spawn(async move {
        relay_srv
            .run_with_signal(async move {
                relay_sd_rx.await.ok();
            })
            .await
    });

    // 2. Spin up PrimaryHub (umh-api) + outbound run_host_relay_dialer
    let (hub_state, hub_addr, hub_sd_tx) =
        spawn_api_server(&hub_db_dir, [0x42u8; 32], NodeRole::PrimaryHub).await;
    let hub_app = build_router(hub_state.clone());
    let admin_jwt = bootstrap_admin(&hub_app, &hub_state).await;

    let (st_r, root_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/storage/roots",
        Some(&admin_jwt),
        Some(json!({
            "name": "Relay Sync Vault",
            "path": hub_vault_dir,
            "storage_class": "FastNvme",
            "access_mode": "ReadWrite"
        })),
    )
    .await;
    assert_eq!(st_r, StatusCode::CREATED, "{root_val}");
    let root_id = root_val["root_id"].as_str().unwrap().to_string();

    let relay_url = format!("umh-relay://127.0.0.1:{ctrl_port}?data_port={data_port}");
    let (ctrl_addr, real_data_addr) = resolve_relay_addrs(&relay_url, None).await.unwrap();
    hub_state.configure_relay_tunnel(
        &relay_url,
        ctrl_addr.to_string(),
        real_data_addr.to_string(),
    );

    let (dial_sd_tx, dial_sd_rx) = oneshot::channel();
    let dial_kp = Arc::clone(&hub_state.device_keypair);
    let dial_tel = Arc::clone(&hub_state.relay_telemetry);
    tokio::spawn(async move {
        run_host_relay_dialer(
            ctrl_addr,
            real_data_addr,
            hub_addr,
            dial_kp,
            dial_tel,
            async move {
                dial_sd_rx.await.ok();
            },
        )
        .await;
    });

    // Wait for Host outbound registration with RelayServer
    for _ in 0..50 {
        if hub_state
            .relay_telemetry
            .connected
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(
        hub_state
            .relay_telemetry
            .connected
            .load(std::sync::atomic::Ordering::Relaxed),
        "Host outbound dialer did not register on relay"
    );

    // 3. Mint Hub-signed RelayAdmissionTicket via API
    let client_kp = Arc::new(DeviceIdentityKeypair::generate());
    let client_pub_hex = hex::encode(client_kp.signing_public());
    let (st_t, t_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/relay/tickets",
        Some(&admin_jwt),
        Some(json!({ "client_public_key_hex": client_pub_hex })),
    )
    .await;
    assert_eq!(st_t, StatusCode::CREATED, "{t_val}");
    let ticket: RelayAdmissionTicket = serde_json::from_value(t_val["ticket"].clone()).unwrap();

    // 4. Insert a raw TCP wire spy between remote client and relay `data_port`
    let spy_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let spy_addr = spy_listener.local_addr().unwrap();
    let wire_capture = Arc::new(tokio::sync::Mutex::new(Vec::<u8>::new()));
    let cap_clone = Arc::clone(&wire_capture);
    let spy_handle = tokio::spawn(async move {
        let (mut inbound, _) = spy_listener.accept().await.unwrap();
        let mut outbound = tokio::net::TcpStream::connect(real_data_addr)
            .await
            .unwrap();
        let (mut ir, mut iw) = inbound.split();
        let (mut or, mut ow) = outbound.split();
        let c1 = Arc::clone(&cap_clone);
        let c2 = Arc::clone(&cap_clone);
        let f1 = async {
            let mut b = [0u8; 4096];
            loop {
                let n = ir.read(&mut b).await.unwrap_or(0);
                if n == 0 {
                    let _ = ow.shutdown().await;
                    break;
                }
                c1.lock().await.extend_from_slice(&b[..n]);
                if ow.write_all(&b[..n]).await.is_err() {
                    break;
                }
            }
        };
        let f2 = async {
            let mut b = [0u8; 4096];
            loop {
                let n = or.read(&mut b).await.unwrap_or(0);
                if n == 0 {
                    let _ = iw.shutdown().await;
                    break;
                }
                c2.lock().await.extend_from_slice(&b[..n]);
                if iw.write_all(&b[..n]).await.is_err() {
                    break;
                }
            }
        };
        tokio::join!(f1, f2);
    });

    // 5. Connect UmhClient E2E encrypted through the blind relay (note dummy unreachable direct URL!)
    let relayed_client = UmhClient::new("http://127.0.0.1:1")
        .unwrap()
        .with_blind_relay(
            spy_addr,
            ticket,
            client_kp,
            Some(hub_state.device_keypair.signing_public()),
        );
    relayed_client.set_token(Some(admin_jwt.clone()));

    let relay_status = relayed_client.relay_status().await.unwrap();
    assert_eq!(relay_status["enabled"], true);
    assert_eq!(relay_status["connected"], true);

    let sync_summary = run_folder_sync(
        &relayed_client,
        &SyncRunConfig {
            root_id: root_id.clone(),
            local_dir: cli_local_dir.clone(),
            prefix: "/".to_string(),
            device_id: "remote-laptop".to_string(),
            chunk_size: DEFAULT_SYNC_CHUNK_SIZE,
            direction: SyncDirection::Bidirectional,
            dry_run: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(sync_summary.files_pushed, 1);

    // Verify synced file arrived intact on Hub vault disk
    let arrived = fs::read_to_string(hub_vault_dir.join("SecretLedger.txt")).unwrap();
    assert_eq!(arrived, secret_payload);

    drop(relayed_client);
    let _ = spy_handle.await;

    // 6. Prove zero plaintext visibility on the relay/wire for auth tokens, HTTP paths, and file contents!
    let captured = wire_capture.lock().await;
    assert!(!captured.is_empty());
    let wire_text = String::from_utf8_lossy(&captured);
    assert!(
        !wire_text.contains(&admin_jwt),
        "Bearer JWT must never appear unencrypted at the relay"
    );
    assert!(
        !wire_text.contains("TOP_SECRET_FINANCIAL_LEDGER_ALPHA_2026"),
        "Synced file plaintext must never appear unencrypted at the relay"
    );
    assert!(
        !wire_text.contains("/api/v1/sync/delta"),
        "HTTP path must never appear unencrypted at the relay"
    );

    let _ = dial_sd_tx.send(());
    let _ = hub_sd_tx.send(());
    let _ = relay_sd_tx.send(());
    let _ = relay_task.await;
    let _ = fs::remove_dir_all(&tmp);
}

#[tokio::test]
async fn test_blake3_delta_sync_bandwidth_savings_conflict_preservation_and_acl() {
    let tmp = std::env::temp_dir().join(format!("umh_522_delta_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let hub_db_dir = tmp.join("hub_db");
    let hub_vault_dir = tmp.join("hub_vault");
    let ro_vault_dir = tmp.join("ro_vault");
    let dev_a_dir = tmp.join("device_a");
    let dev_b_dir = tmp.join("device_b");
    for d in [
        &hub_db_dir,
        &hub_vault_dir,
        &ro_vault_dir,
        &dev_a_dir,
        &dev_b_dir,
    ] {
        fs::create_dir_all(d).unwrap();
    }

    let (hub_state, hub_addr, hub_sd_tx) =
        spawn_api_server(&hub_db_dir, [0x77u8; 32], NodeRole::PrimaryHub).await;
    let hub_app = build_router(hub_state.clone());
    let admin_jwt = bootstrap_admin(&hub_app, &hub_state).await;

    let (st_rw, rw_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/storage/roots",
        Some(&admin_jwt),
        Some(json!({
            "name": "Sync ReadWrite Vault",
            "path": hub_vault_dir,
            "storage_class": "FastNvme",
            "access_mode": "ReadWrite"
        })),
    )
    .await;
    assert_eq!(st_rw, StatusCode::CREATED);
    let rw_root_id = rw_val["root_id"].as_str().unwrap().to_string();

    let (st_ro, ro_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/storage/roots",
        Some(&admin_jwt),
        Some(json!({
            "name": "Sync ReadOnly Archive",
            "path": ro_vault_dir,
            "storage_class": "LocalDisk",
            "access_mode": "ReadOnly"
        })),
    )
    .await;
    assert_eq!(st_ro, StatusCode::CREATED);
    let ro_root_id = ro_val["root_id"].as_str().unwrap().to_string();

    // 1. Device A creates 1 MiB binary dataset + Notes.txt and runs initial push
    let mut dataset = vec![0u8; 1024 * 1024]; // 16 x 64 KiB chunks
    for (i, b) in dataset.iter_mut().enumerate() {
        *b = ((i * 17 + 3) % 251) as u8;
    }
    fs::create_dir_all(dev_a_dir.join("Team")).unwrap();
    fs::write(dev_a_dir.join("Team").join("Dataset.bin"), &dataset).unwrap();
    fs::write(dev_a_dir.join("Team").join("Notes.txt"), "Baseline v1\n").unwrap();

    let client = UmhClient::new(&format!("http://{hub_addr}"))
        .unwrap()
        .with_token(admin_jwt.clone());

    let res_a1 = run_folder_sync(
        &client,
        &SyncRunConfig {
            root_id: rw_root_id.clone(),
            local_dir: dev_a_dir.clone(),
            prefix: "/".to_string(),
            device_id: "laptop-a".to_string(),
            chunk_size: DEFAULT_SYNC_CHUNK_SIZE,
            direction: SyncDirection::Bidirectional,
            dry_run: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(res_a1.files_pushed, 2);

    // 2. Device B pulls initial snapshot cleanly
    let res_b1 = run_folder_sync(
        &client,
        &SyncRunConfig {
            root_id: rw_root_id.clone(),
            local_dir: dev_b_dir.clone(),
            prefix: "/".to_string(),
            device_id: "desktop-b".to_string(),
            chunk_size: DEFAULT_SYNC_CHUNK_SIZE,
            direction: SyncDirection::Bidirectional,
            dry_run: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(res_b1.files_pulled, 2);
    assert_eq!(
        fs::read(dev_b_dir.join("Team").join("Dataset.bin")).unwrap(),
        dataset
    );

    // 3. Re-running sync with zero changes transfers 0 bytes
    let res_noop = run_folder_sync(
        &client,
        &SyncRunConfig {
            root_id: rw_root_id.clone(),
            local_dir: dev_a_dir.clone(),
            prefix: "/".to_string(),
            device_id: "laptop-a".to_string(),
            chunk_size: DEFAULT_SYNC_CHUNK_SIZE,
            direction: SyncDirection::Bidirectional,
            dry_run: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(res_noop.files_unchanged, 2);
    assert_eq!(res_noop.total_bytes_transferred, 0);

    // 4. Device A edits ONLY 512 bytes inside chunk #7 of 1 MiB Dataset.bin -> verifies >= 80% bandwidth saved!
    let edit_a_offset = 7 * DEFAULT_SYNC_CHUNK_SIZE + 64;
    for b in &mut dataset[edit_a_offset..edit_a_offset + 512] {
        *b ^= 0x5A;
    }
    fs::write(dev_a_dir.join("Team").join("Dataset.bin"), &dataset).unwrap();

    let res_a_delta = run_folder_sync(
        &client,
        &SyncRunConfig {
            root_id: rw_root_id.clone(),
            local_dir: dev_a_dir.clone(),
            prefix: "/".to_string(),
            device_id: "laptop-a".to_string(),
            chunk_size: DEFAULT_SYNC_CHUNK_SIZE,
            direction: SyncDirection::Bidirectional,
            dry_run: false,
        },
    )
    .await
    .unwrap();
    assert_eq!(res_a_delta.files_pushed, 1);
    assert_eq!(res_a_delta.conflicts_preserved, 0);
    assert_eq!(
        res_a_delta.total_bytes_transferred,
        DEFAULT_SYNC_CHUNK_SIZE as u64
    );
    assert!(
        res_a_delta.bandwidth_savings_percent >= 90.0,
        "Expected >= 90% savings on 1 MiB partial edit, got {}",
        res_a_delta.bandwidth_savings_percent
    );
    assert_eq!(
        fs::read(hub_vault_dir.join("Team").join("Dataset.bin")).unwrap(),
        dataset
    );

    // 5. Offline concurrent conflict on Device B (edits chunk #12 of stale Dataset.bin & edits Notes.txt concurrently)
    // Wait: let's also push Notes.txt v2 from Device A so BOTH files diverge on Hub vs Device B!
    fs::write(
        dev_a_dir.join("Team").join("Notes.txt"),
        "Device A authoritative note\n",
    )
    .unwrap();
    let _ = run_folder_sync(
        &client,
        &SyncRunConfig {
            root_id: rw_root_id.clone(),
            local_dir: dev_a_dir.clone(),
            prefix: "/".to_string(),
            device_id: "laptop-a".to_string(),
            chunk_size: DEFAULT_SYNC_CHUNK_SIZE,
            direction: SyncDirection::Bidirectional,
            dry_run: false,
        },
    )
    .await
    .unwrap();

    // Device B (whose baseline is still v1!) modifies chunk #12 of Dataset.bin & writes diverging Notes.txt
    {
        let mut f_b = OpenOptions::new()
            .read(true)
            .write(true)
            .open(dev_b_dir.join("Team").join("Dataset.bin"))
            .unwrap();
        let mut chunk12 = vec![0u8; 256];
        let pos = (12 * DEFAULT_SYNC_CHUNK_SIZE) as u64;
        f_b.seek(SeekFrom::Start(pos)).unwrap();
        f_b.read_exact(&mut chunk12).unwrap();
        for b in &mut chunk12 {
            *b ^= 0xFF;
        }
        f_b.seek(SeekFrom::Start(pos)).unwrap();
        f_b.write_all(&chunk12).unwrap();
    }
    fs::write(
        dev_b_dir.join("Team").join("Notes.txt"),
        "Device B offline edit\n",
    )
    .unwrap();

    let res_b_conflict = run_folder_sync(
        &client,
        &SyncRunConfig {
            root_id: rw_root_id.clone(),
            local_dir: dev_b_dir.clone(),
            prefix: "/".to_string(),
            device_id: "desktop-b".to_string(),
            chunk_size: DEFAULT_SYNC_CHUNK_SIZE,
            direction: SyncDirection::Bidirectional,
            dry_run: false,
        },
    )
    .await
    .unwrap();

    assert_eq!(res_b_conflict.conflicts_preserved, 2, "{res_b_conflict:?}");
    assert!(
        res_b_conflict
            .conflict_paths
            .iter()
            .any(|p| p.contains(".conflict.desktop-b.") && p.ends_with(".bin")),
        "missing Dataset .conflict file: {:?}",
        res_b_conflict.conflict_paths
    );
    assert!(
        res_b_conflict
            .conflict_paths
            .iter()
            .any(|p| p.contains(".conflict.desktop-b.") && p.ends_with(".txt")),
        "missing Notes .conflict file: {:?}",
        res_b_conflict.conflict_paths
    );
    // Original Hub files remained intact & Device B converged cleanly too without data loss
    assert_eq!(
        fs::read_to_string(hub_vault_dir.join("Team").join("Notes.txt")).unwrap(),
        "Device A authoritative note\n"
    );
    assert_eq!(
        fs::read_to_string(dev_b_dir.join("Team").join("Notes.txt")).unwrap(),
        "Device A authoritative note\n"
    );
    let hub_team_entries: Vec<String> = fs::read_dir(hub_vault_dir.join("Team"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(hub_team_entries
        .iter()
        .any(|n| n.starts_with("Notes.conflict.desktop-b.") && n.ends_with(".txt")));

    // 6. Security guards: ReadOnly root rejects POST /api/v1/sync/delta (403) & traversal rejected (400)
    let (st_ro_push, ro_push_err) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/sync/delta",
        Some(&admin_jwt),
        Some(json!({
            "root_id": ro_root_id,
            "rel_path": "/Blocked.txt",
            "total_size_bytes": 4,
            "chunk_size": DEFAULT_SYNC_CHUNK_SIZE,
            "final_blake3": blake3::hash(b"test").to_hex().to_string(),
            "ops": [{
                "kind": "inline",
                "len": 4,
                "blake3": blake3::hash(b"test").to_hex().to_string(),
                "data_base64": "dGVzdA=="
            }]
        })),
    )
    .await;
    assert_eq!(st_ro_push, StatusCode::FORBIDDEN);
    assert_eq!(ro_push_err["error"]["code"], "READ_ONLY_VIOLATION");

    let (st_trav, _) = oneshot_json(
        &hub_app,
        Method::GET,
        &format!("/api/v1/sync/manifest?root_id={rw_root_id}&prefix=/../../etc"),
        Some(&admin_jwt),
        None,
    )
    .await;
    assert_eq!(st_trav, StatusCode::FORBIDDEN);

    let _ = hub_sd_tx.send(());
    let _ = fs::remove_dir_all(&tmp);
}
