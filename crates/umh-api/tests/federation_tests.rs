//! Multi-node live HTTP federation, Ed25519 pairing, catalog sync, O(1) HTTP 206 stream proxy,
//! ACL/read-only invariants, offline graceful degradation, and SQLite restart tests (`Subphase 5.2.1`).

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;
use tower::ServiceExt;
use umh_api::{build_router, routes::media::run_media_scan, ApiServerConfig, AppState, NodeRole};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_storage::SqliteDb;

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn boot_node_with_db(
    role: NodeRole,
    node_name: &str,
    db_path: &std::path::Path,
    seed: [u8; 32],
    pair_token: Option<&str>,
    prebound_listener: Option<TcpListener>,
) -> (
    AppState,
    String,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<()>,
) {
    let db = SqliteDb::open_and_migrate(db_path).await.unwrap();
    let listener = match prebound_listener {
        Some(l) => l,
        None => TcpListener::bind("127.0.0.1:0").await.unwrap(),
    };
    let local_addr = listener.local_addr().unwrap();
    let base_url = format!("http://{local_addr}");

    let mut cfg = ApiServerConfig::test_config();
    cfg.bind_addr = local_addr.to_string();
    cfg.node_role = role;

    let keypair = DeviceIdentityKeypair::from_seed(&seed);
    let mut state = AppState::new(cfg, keypair, Some(db));
    state.account_manager = std::sync::Arc::new(umh_identity::AccountManager::fast_test());
    state.configure_federation(
        Some(node_name.to_string()),
        Some(base_url.clone()),
        pair_token.map(ToOwned::to_owned),
    );
    state
        .storage_manager
        .load_persisted_roots(&state.device_id())
        .await
        .unwrap();
    state.hydrate_identity_from_db().await.unwrap();
    state.hydrate_federation_from_db().await.unwrap();

    let app =
        build_router(state.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            })
            .await;
    });

    (state, base_url, shutdown_tx, handle)
}

async fn oneshot_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let req_body = match body {
        Some(v) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = app
        .clone()
        .oneshot(builder.body(req_body).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json_val = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes).to_string() }))
    };
    (status, json_val)
}

async fn bootstrap_and_login(app: &axum::Router, state: &AppState, username: &str) -> String {
    let setup_tok = state.bootstrap_manager.get_token().unwrap();
    let (st, _) = oneshot_json(
        app,
        Method::POST,
        "/api/v1/auth/bootstrap",
        None,
        Some(json!({
            "token": setup_tok,
            "username": username,
            "password": "FedAdminPass!2026"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st_l, body_l) = oneshot_json(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": username,
            "password": "FedAdminPass!2026"
        })),
    )
    .await;
    assert_eq!(st_l, StatusCode::OK);
    body_l["access_token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn test_federation_two_node_enroll_browse_search_http206_stream_acl_offline_and_restart() {
    let temp = unique_temp_dir("umh_fed_e2e");
    let node_db = temp.join("storage_node.db");
    let hub_db = temp.join("primary_hub.db");
    let vault_dir = temp.join("node_vault");
    std::fs::create_dir_all(&vault_dir).unwrap();

    // Generate a real tiny H.264 MP4 on the remote StorageNode so ffprobe + scanner index it cleanly
    let mp4_path = vault_dir.join("Ocean_Quest_2025.mp4");
    let ff_status = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=160x120:d=1",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            mp4_path.to_str().unwrap(),
        ])
        .status();
    let video_bytes = if matches!(ff_status, Ok(s) if s.success()) && mp4_path.is_file() {
        std::fs::read(&mp4_path).unwrap()
    } else {
        let fallback: Vec<u8> = (0..1024).map(|i| ((i * 17 + 3) % 256) as u8).collect();
        std::fs::write(&mp4_path, &fallback).unwrap();
        fallback
    };
    std::fs::write(
        vault_dir.join("Sample.txt"),
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
    )
    .unwrap();
    // Minimal JPEG bytes for photo catalog discovery
    std::fs::write(
        vault_dir.join("Alps.jpg"),
        [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0xFF, 0xD9,
        ],
    )
    .unwrap();

    let node_seed = [0x11_u8; 32];
    let hub_seed = [0x22_u8; 32];

    let (node_state, node_url, node_shutdown, node_task) = boot_node_with_db(
        NodeRole::StorageNode,
        "Studio-NAS",
        &node_db,
        node_seed,
        Some("node-secret-521"),
        None,
    )
    .await;
    let node_port: u16 = node_url.rsplit(':').next().unwrap().parse().unwrap();

    let (hub_state, _hub_url, hub_shutdown, hub_task) = boot_node_with_db(
        NodeRole::PrimaryHub,
        "LivingRoom-Hub",
        &hub_db,
        hub_seed,
        None,
        None,
    )
    .await;

    let node_app = build_router(node_state.clone());
    let hub_app = build_router(hub_state.clone());

    let node_token = bootstrap_and_login(&node_app, &node_state, "node_admin").await;
    let hub_token = bootstrap_and_login(&hub_app, &hub_state, "hub_admin").await;

    // 1. Enroll local storage root on StorageNode & scan its catalog
    let (st_enr, enr_body) = oneshot_json(
        &node_app,
        Method::POST,
        "/api/v1/storage/roots",
        Some(&node_token),
        Some(json!({
            "name": "NAS Media Vault",
            "path": vault_dir.to_string_lossy().to_string(),
            "storage_class": "NetworkShare",
            "access_mode": "ReadWrite"
        })),
    )
    .await;
    assert_eq!(st_enr, StatusCode::CREATED, "enroll root: {enr_body}");
    let remote_root_id = enr_body["root_id"].as_str().unwrap().to_string();

    let (discovered, _probed, _skipped, quarantined) =
        run_media_scan(&node_state, None, true).await.unwrap();
    assert!(discovered >= 2, "expected movie + photo, got {discovered}");
    assert_eq!(quarantined, 0, "expected zero quarantined files");
    assert!(
        !node_state
            .media_catalog
            .read()
            .unwrap()
            .all_movies()
            .is_empty(),
        "StorageNode should index Ocean_Quest_2025.mp4 as a Movie"
    );

    // 2. Enroll StorageNode from PrimaryHub using cryptographic Ed25519 invite/proposal handshake
    let (st_fed, fed_body) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/federation/nodes",
        Some(&hub_token),
        Some(json!({
            "endpoint_url": node_url,
            "pair_token": "node-secret-521"
        })),
    )
    .await;
    assert_eq!(st_fed, StatusCode::CREATED, "enroll node: {fed_body}");
    assert_eq!(fed_body["node_name"], "Studio-NAS");
    assert_eq!(fed_body["is_online"], true, "fed_body={fed_body}");
    assert!(
        fed_body["shared_roots_count"].as_u64().unwrap() >= 1,
        "fed_body={fed_body}"
    );
    assert!(
        fed_body["media_items_count"].as_u64().unwrap() >= 1,
        "fed_body={fed_body}"
    );
    let fed_node_id = fed_body["node_id"].as_str().unwrap().to_string();

    // 3. Verify unified /storage/roots lists the remote root as ReadOnly + is_remote: true
    let (st_roots, roots_val) = oneshot_json(
        &hub_app,
        Method::GET,
        "/api/v1/storage/roots",
        Some(&hub_token),
        None,
    )
    .await;
    assert_eq!(st_roots, StatusCode::OK);
    let remote_root_view = roots_val
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["is_remote"] == true)
        .expect("Remote federated root missing from /storage/roots")
        .clone();
    assert_eq!(remote_root_view["node_name"], "Studio-NAS");
    assert_eq!(remote_root_view["access_mode"], "ReadOnly");
    assert_eq!(remote_root_view["status"], "Active");
    let virtual_root_id = remote_root_view["root_id"].as_str().unwrap().to_string();

    // 4. Verify unified Media Library (/movies, /photos, /search) surfaces remote StorageNode items
    let (st_mv, mv_val) = oneshot_json(
        &hub_app,
        Method::GET,
        "/api/v1/media/movies",
        Some(&hub_token),
        None,
    )
    .await;
    assert_eq!(st_mv, StatusCode::OK);
    let fed_movie = mv_val
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"].as_str().unwrap().starts_with("fed__"))
        .unwrap_or_else(|| {
            panic!("Federated movie missing in PrimaryHub /media/movies: mv_val={mv_val}, fed_body={fed_body}")
        })
        .clone();
    let fed_movie_id = fed_movie["id"].as_str().unwrap().to_string();
    let fed_version_id = fed_movie["versions"][0]["version_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(fed_movie["versions"][0]["host_id"], "Studio-NAS");

    let (st_srch, srch_val) = oneshot_json(
        &hub_app,
        Method::GET,
        "/api/v1/search?q=Ocean",
        Some(&hub_token),
        None,
    )
    .await;
    assert_eq!(st_srch, StatusCode::OK);
    assert!(!srch_val["movies"].as_array().unwrap().is_empty());

    // 5. Verify Remote Files browse + O(1) HTTP 206 byte-range file download proxy
    let (st_br, br_val) = oneshot_json(
        &hub_app,
        Method::GET,
        &format!("/api/v1/files/browse?root_id={virtual_root_id}&path=/"),
        Some(&hub_token),
        None,
    )
    .await;
    assert_eq!(st_br, StatusCode::OK);
    assert!(br_val["entries"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["name"] == "Sample.txt" && e["is_readonly"] == true));

    let range_req = Request::builder()
        .method(Method::GET)
        .uri(format!(
            "/api/v1/files/download?root_id={virtual_root_id}&path=/Sample.txt"
        ))
        .header(header::AUTHORIZATION, format!("Bearer {hub_token}"))
        .header(header::RANGE, "bytes=5-14")
        .body(Body::empty())
        .unwrap();
    let dl_resp = hub_app.clone().oneshot(range_req).await.unwrap();
    assert_eq!(dl_resp.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        dl_resp
            .headers()
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok()),
        Some("bytes 5-14/36")
    );
    let dl_bytes = dl_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&dl_bytes[..], b"FGHIJKLMNO");

    // 6. Verify Streaming Session creation + HTTP 206 direct video streaming proxy
    let (st_sess, sess_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/streaming/sessions",
        Some(&hub_token),
        Some(json!({
            "media_id": fed_movie_id,
            "version_id": fed_version_id,
            "client_profile": umh_streaming::matrix::ClientDeviceProfile::web_chrome()
        })),
    )
    .await;
    assert_eq!(st_sess, StatusCode::OK, "session: {sess_val}");

    let stream_req = Request::builder()
        .method(Method::GET)
        .uri(format!(
            "/api/v1/streaming/direct/{fed_movie_id}/{fed_version_id}"
        ))
        .header(header::AUTHORIZATION, format!("Bearer {hub_token}"))
        .header(header::RANGE, "bytes=0-31")
        .body(Body::empty())
        .unwrap();
    let stream_resp = hub_app.clone().oneshot(stream_req).await.unwrap();
    assert_eq!(stream_resp.status(), StatusCode::PARTIAL_CONTENT);
    let stream_slice = stream_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&stream_slice[..], &video_bytes[0..32]);

    // 7. Read-Only Enforcement on Federated Roots
    let (st_mk, mk_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/files/mkdir",
        Some(&hub_token),
        Some(json!({
            "root_id": virtual_root_id,
            "path": "/AttemptedWrite"
        })),
    )
    .await;
    assert_eq!(st_mk, StatusCode::FORBIDDEN, "{mk_val}");
    assert_eq!(mk_val["error"]["code"], "FEDERATION_READ_ONLY");

    // 8. Per-Root ACL isolation on PrimaryHub covers federated roots
    let (st_u, u_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/admin/users",
        Some(&hub_token),
        Some(json!({
            "username": "restricted_viewer",
            "password": "UserPass!2026",
            "role": "standard_user"
        })),
    )
    .await;
    assert_eq!(st_u, StatusCode::CREATED, "{u_val}");
    // Put explicit ACL grant allowing only a dummy root so strict ACLs activate
    let (st_acl, _) = oneshot_json(
        &hub_app,
        Method::PUT,
        &format!("/api/v1/storage/roots/{virtual_root_id}/acl"),
        Some(&hub_token),
        Some(json!({
            "principal_type": "role",
            "principal_id": "standard_user",
            "permission": "none"
        })),
    )
    .await;
    assert_eq!(st_acl, StatusCode::OK);

    let (_, ul_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "restricted_viewer",
            "password": "UserPass!2026"
        })),
    )
    .await;
    let viewer_token = ul_val["access_token"].as_str().unwrap();

    let (st_vm, vm_val) = oneshot_json(
        &hub_app,
        Method::GET,
        "/api/v1/media/movies",
        Some(viewer_token),
        None,
    )
    .await;
    assert_eq!(st_vm, StatusCode::OK);
    assert!(vm_val.as_array().unwrap().is_empty());

    let (st_vs, _) = oneshot_json(
        &hub_app,
        Method::GET,
        &format!("/api/v1/files/browse?root_id={virtual_root_id}&path=/"),
        Some(viewer_token),
        None,
    )
    .await;
    assert_eq!(st_vs, StatusCode::FORBIDDEN);

    // 9. Graceful Degradation when StorageNode goes Offline
    let _ = node_shutdown.send(());
    let _ = node_task.await;

    let (st_sync_off, off_val) = oneshot_json(
        &hub_app,
        Method::POST,
        &format!("/api/v1/federation/nodes/{fed_node_id}/sync"),
        Some(&hub_token),
        None,
    )
    .await;
    assert_eq!(st_sync_off, StatusCode::OK);
    assert_eq!(off_val["is_online"], false);

    // Cached movies remain visible cleanly; streaming/browsing fails fast with 503 FEDERATION_NODE_OFFLINE
    let (st_mv_off, mv_off_val) = oneshot_json(
        &hub_app,
        Method::GET,
        "/api/v1/media/movies",
        Some(&hub_token),
        None,
    )
    .await;
    assert_eq!(st_mv_off, StatusCode::OK);
    assert!(!mv_off_val.as_array().unwrap().is_empty());

    let (st_br_off, br_off_val) = oneshot_json(
        &hub_app,
        Method::GET,
        &format!("/api/v1/files/browse?root_id={virtual_root_id}&path=/"),
        Some(&hub_token),
        None,
    )
    .await;
    assert_eq!(st_br_off, StatusCode::SERVICE_UNAVAILABLE, "{br_off_val}");
    assert_eq!(br_off_val["error"]["code"], "FEDERATION_NODE_OFFLINE");

    // 10. StorageNode Reboots from SQLite on same port & seamlessly recovers
    let rebound_listener = TcpListener::bind(format!("127.0.0.1:{node_port}"))
        .await
        .unwrap();
    let (node_state2, _node_url2, node_shutdown2, node_task2) = boot_node_with_db(
        NodeRole::StorageNode,
        "Studio-NAS",
        &node_db,
        node_seed,
        None,
        Some(rebound_listener),
    )
    .await;
    let _ = run_media_scan(&node_state2, None, false).await;

    let (st_sync_on, on_val) = oneshot_json(
        &hub_app,
        Method::POST,
        &format!("/api/v1/federation/nodes/{fed_node_id}/sync"),
        Some(&hub_token),
        None,
    )
    .await;
    assert_eq!(st_sync_on, StatusCode::OK);
    assert_eq!(on_val["is_online"], true);

    let stream_req2 = Request::builder()
        .method(Method::GET)
        .uri(format!(
            "/api/v1/streaming/direct/{fed_movie_id}/{fed_version_id}"
        ))
        .header(header::AUTHORIZATION, format!("Bearer {hub_token}"))
        .header(header::RANGE, "bytes=16-31")
        .body(Body::empty())
        .unwrap();
    let stream_resp2 = hub_app.clone().oneshot(stream_req2).await.unwrap();
    assert_eq!(stream_resp2.status(), StatusCode::PARTIAL_CONTENT);
    let stream_slice2 = stream_resp2.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&stream_slice2[..], &video_bytes[16..32]);
    let _ = remote_root_id;

    let _ = node_shutdown2.send(());
    let _ = node_task2.await;
    let _ = hub_shutdown.send(());
    let _ = hub_task.await;
    let _ = std::fs::remove_dir_all(&temp);
}

#[tokio::test]
async fn test_federation_invite_join_replay_defense_and_instant_revocation() {
    let temp = unique_temp_dir("umh_fed_revoke");
    let node_db = temp.join("node.db");
    let hub_db = temp.join("hub.db");
    let vault_dir = temp.join("vault");
    std::fs::create_dir_all(&vault_dir).unwrap();
    std::fs::write(vault_dir.join("Readme.txt"), b"Trusted Node Content").unwrap();

    let (node_state, node_url, node_shutdown, node_task) = boot_node_with_db(
        NodeRole::StorageNode,
        "Laptop-Node",
        &node_db,
        [0x33; 32],
        Some("pair-333"),
        None,
    )
    .await;
    let (hub_state, hub_url, hub_shutdown, hub_task) = boot_node_with_db(
        NodeRole::PrimaryHub,
        "Core-Hub",
        &hub_db,
        [0x44; 32],
        None,
        None,
    )
    .await;

    let node_app = build_router(node_state.clone());
    let hub_app = build_router(hub_state.clone());
    let node_tok = bootstrap_and_login(&node_app, &node_state, "nadmin").await;
    let hub_tok = bootstrap_and_login(&hub_app, &hub_state, "hadmin").await;

    let (st_er, _) = oneshot_json(
        &node_app,
        Method::POST,
        "/api/v1/storage/roots",
        Some(&node_tok),
        Some(json!({
            "name": "Laptop Docs",
            "path": vault_dir.to_string_lossy().to_string()
        })),
    )
    .await;
    assert_eq!(st_er, StatusCode::CREATED);

    // 1. Invite-first handshake: Hub generates invitation -> Node calls /join (pushes proposal to Hub)
    let (st_inv, inv_val) = oneshot_json(
        &hub_app,
        Method::POST,
        "/api/v1/federation/invitations",
        Some(&hub_tok),
        Some(json!({ "hub_endpoint_url": hub_url, "ttl_seconds": 600 })),
    )
    .await;
    assert_eq!(st_inv, StatusCode::CREATED, "{inv_val}");

    let (st_join, join_val) = oneshot_json(
        &node_app,
        Method::POST,
        "/api/v1/federation/join",
        Some(&node_tok),
        Some(json!({
            "invitation": inv_val["invitation"],
            "push_to_hub": true
        })),
    )
    .await;
    assert_eq!(st_join, StatusCode::OK, "{join_val}");
    assert_eq!(join_val["hub_confirmed"], true);

    // Node appears on Hub immediately
    let (st_ln, ln_val) = oneshot_json(
        &hub_app,
        Method::GET,
        "/api/v1/federation/nodes",
        Some(&hub_tok),
        None,
    )
    .await;
    assert_eq!(st_ln, StatusCode::OK);
    let node_id = ln_val[0]["node_id"].as_str().unwrap().to_string();

    // 2. Nonce Replay Defense on StorageNode /export/catalog
    let now_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let nonce = "abcdef0123456789abcdef0123456789";
    let pq = "/api/v1/federation/export/catalog";
    let canonical = format!("UMH_FED_REQ:GET:{pq}:{now_s}:{nonce}");
    let sig = hub_state.device_keypair.sign(canonical.as_bytes());
    let req1 = Request::builder()
        .method(Method::GET)
        .uri(pq)
        .header("x-umh-fed-hub-id", hub_state.device_id())
        .header("x-umh-fed-timestamp", now_s.to_string())
        .header("x-umh-fed-nonce", nonce)
        .header("x-umh-fed-signature", hex::encode(sig))
        .body(Body::empty())
        .unwrap();
    let resp1 = node_app.clone().oneshot(req1).await.unwrap();
    assert_eq!(resp1.status(), StatusCode::OK);

    let req_replay = Request::builder()
        .method(Method::GET)
        .uri(pq)
        .header("x-umh-fed-hub-id", hub_state.device_id())
        .header("x-umh-fed-timestamp", now_s.to_string())
        .header("x-umh-fed-nonce", nonce)
        .header("x-umh-fed-signature", hex::encode(sig))
        .body(Body::empty())
        .unwrap();
    let resp_replay = node_app.clone().oneshot(req_replay).await.unwrap();
    assert_eq!(resp_replay.status(), StatusCode::UNAUTHORIZED);

    // 3. Unilateral revocation on StorageNode severs PrimaryHub sync immediately
    let hub_id = hub_state.device_id();
    let (st_rev, _) = oneshot_json(
        &node_app,
        Method::DELETE,
        &format!("/api/v1/federation/trusted-hubs/{hub_id}"),
        Some(&node_tok),
        None,
    )
    .await;
    assert_eq!(st_rev, StatusCode::OK);

    let (st_sync_rev, sync_rev_val) = oneshot_json(
        &hub_app,
        Method::POST,
        &format!("/api/v1/federation/nodes/{node_id}/sync"),
        Some(&hub_tok),
        None,
    )
    .await;
    assert_eq!(st_sync_rev, StatusCode::OK);
    assert_eq!(sync_rev_val["is_online"], false);

    // 4. PrimaryHub revokes peer node cleanly
    let (st_del, del_val) = oneshot_json(
        &hub_app,
        Method::DELETE,
        &format!("/api/v1/federation/nodes/{node_id}"),
        Some(&hub_tok),
        None,
    )
    .await;
    assert_eq!(st_del, StatusCode::OK, "{del_val}");

    let (st_ln2, ln2_val) = oneshot_json(
        &hub_app,
        Method::GET,
        "/api/v1/federation/nodes",
        Some(&hub_tok),
        None,
    )
    .await;
    assert_eq!(st_ln2, StatusCode::OK);
    assert!(ln2_val.as_array().unwrap().is_empty());

    let _ = node_shutdown.send(());
    let _ = node_task.await;
    let _ = hub_shutdown.send(());
    let _ = hub_task.await;
    let _ = std::fs::remove_dir_all(&temp);
    let _ = node_url;
}
