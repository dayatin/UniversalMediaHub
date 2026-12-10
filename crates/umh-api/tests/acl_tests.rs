//! Cross-user isolation and per-root ACL enforcement integration tests (`Subphase 1.2.2`, `FR-IAM-008`).

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use umh_api::{build_router, config::ApiServerConfig, AppState};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_identity::AccountRole;
use umh_storage::{manager::EnrollRootRequest, SqliteDb, StorageAccessMode, StorageClass};
use umh_streaming::matrix::ClientDeviceProfile;

static ACL_TEST_COUNTER: AtomicUsize = AtomicUsize::new(1);

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let id = ACL_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{}_{}_{}", std::process::id(), now, id));
    fs::create_dir_all(&dir).unwrap();
    dir
}

async fn send_request(
    app: &Router,
    method: &str,
    uri: &str,
    json_body: Option<Value>,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let body = if let Some(b) = json_body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&b).unwrap())
    } else {
        Body::empty()
    };
    let req = builder.body(body).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn create_auth(state: &AppState, username: &str, role: AccountRole) -> (String, String) {
    let acc = state
        .account_manager
        .create_account(username, "StrongAclPass123!", role)
        .unwrap();
    let pair = state
        .session_token_manager
        .create_session(&acc.id, None, "acl_test_device", role)
        .unwrap();
    (acc.id, pair.access_token)
}

#[tokio::test]
async fn test_per_root_acl_isolation_across_files_media_and_streaming() {
    let temp_dir = unique_temp_dir("umh_acl_iso");
    let db_path = temp_dir.join("umh.db");
    let root_a_dir = temp_dir.join("root_a");
    let root_b_dir = temp_dir.join("root_b");
    fs::create_dir_all(&root_a_dir).unwrap();
    fs::create_dir_all(&root_b_dir).unwrap();

    // Seed Root A and Root B files (docs, movies, episodes, photos, music)
    let gen_video = |dest: &std::path::Path| -> bool {
        std::process::Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=64x64:d=0.2",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=44100:cl=stereo",
                "-t",
                "0.2",
                "-c:v",
                "libx264",
                "-c:a",
                "aac",
            ])
            .arg(dest)
            .status()
            .is_ok_and(|s| s.success())
    };
    let gen_audio = |dest: &std::path::Path| -> bool {
        std::process::Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=44100:cl=stereo",
                "-t",
                "0.2",
            ])
            .arg(dest)
            .status()
            .is_ok_and(|s| s.success())
    };

    fs::write(root_a_dir.join("alpha_secret.txt"), b"Alpha Doc").unwrap();
    let mov_a_path = root_a_dir.join("AlphaMovie (2025).mp4");
    if !gen_video(&mov_a_path) {
        fs::write(&mov_a_path, b"fake_mp4_a").unwrap();
    }
    fs::write(root_a_dir.join("AlphaPhoto.png"), [0x89, 0x50, 0x4E, 0x47]).unwrap();

    fs::write(root_b_dir.join("bravo_vault.txt"), b"Bravo Top Secret").unwrap();
    let mov_b_path = root_b_dir.join("BravoMovie (2026).mp4");
    if !gen_video(&mov_b_path) {
        fs::write(&mov_b_path, b"fake_mp4_b").unwrap();
    }
    let ep_b_path = root_b_dir.join("BravoShow S01E01.mp4");
    if !gen_video(&ep_b_path) {
        fs::write(&ep_b_path, b"fake_ep_b").unwrap();
    }
    fs::write(root_b_dir.join("BravoPhoto.png"), [0x89, 0x50, 0x4E, 0x47]).unwrap();
    let track_b_path = root_b_dir.join("BravoSong.mp3");
    if !gen_audio(&track_b_path) {
        fs::write(&track_b_path, b"fake_mp3_b").unwrap();
    }

    let host_seed = [7u8; 32];
    let signing_key = [9u8; 32];

    let alice_id: String;
    let bob_id: String;
    let root_a_id: String;
    let root_b_id: String;
    let mov_a_id: String;
    let mov_b_id: String;
    let mov_b_ver: String;
    let series_b_id: String;
    let photo_b_id: String;
    let admin_session_id_for_root_b: String;

    // Boot #1: Enroll roots, scan library, configure per-root ACLs, persist to SQLite
    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state = AppState::new(
            ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&host_seed),
            Some(db),
        )
        .with_session_signing_key(signing_key);
        let _ = state
            .storage_manager
            .load_persisted_roots(&state.device_id())
            .await
            .unwrap();
        let _ = state.hydrate_identity_from_db().await.unwrap();

        let (_super_id, super_token) = create_auth(&state, "acl_super", AccountRole::SuperAdmin);
        state
            .persist_account(
                &state
                    .account_manager
                    .get_account_by_username("acl_super")
                    .unwrap(),
            )
            .await;

        let (_host_id, host_token) = create_auth(&state, "acl_host", AccountRole::HostAdmin);
        state
            .persist_account(
                &state
                    .account_manager
                    .get_account_by_username("acl_host")
                    .unwrap(),
            )
            .await;

        let (aid, alice_tok_b1) = create_auth(&state, "alice", AccountRole::StandardUser);
        alice_id = aid;
        state
            .persist_account(
                &state
                    .account_manager
                    .get_account_by_username("alice")
                    .unwrap(),
            )
            .await;

        let (bid, _bob_tok) = create_auth(&state, "bob", AccountRole::StandardUser);
        bob_id = bid;
        state
            .persist_account(
                &state
                    .account_manager
                    .get_account_by_username("bob")
                    .unwrap(),
            )
            .await;

        let root_a = state
            .storage_manager
            .enroll_root(
                EnrollRootRequest {
                    name: "Root A".into(),
                    path: root_a_dir.to_string_lossy().to_string(),
                    storage_class: Some(StorageClass::FastNvme),
                    access_mode: Some(StorageAccessMode::ReadWrite),
                    quota_bytes: None,
                    versioning_enabled: Some(false),
                },
                "test_host",
            )
            .await
            .unwrap();
        root_a_id = root_a.root_id;

        let root_b = state
            .storage_manager
            .enroll_root(
                EnrollRootRequest {
                    name: "Root B".into(),
                    path: root_b_dir.to_string_lossy().to_string(),
                    storage_class: Some(StorageClass::LocalDisk),
                    access_mode: Some(StorageAccessMode::ReadWrite),
                    quota_bytes: None,
                    versioning_enabled: Some(false),
                },
                "test_host",
            )
            .await
            .unwrap();
        root_b_id = root_b.root_id;

        let app = build_router(state.clone());

        // Trigger media scan
        let (status, _) = send_request(
            &app,
            "POST",
            "/api/v1/media/scan",
            Some(json!({})),
            Some(&super_token),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);

        // Wait briefly for catalog population from scan (scan endpoint runs synchronously)
        let (_, movies) = send_request(
            &app,
            "GET",
            "/api/v1/media/movies",
            None,
            Some(&super_token),
        )
        .await;
        let movies_arr = movies.as_array().unwrap();
        let mov_a = movies_arr
            .iter()
            .find(|m| m["title"].as_str().unwrap().contains("Alpha"))
            .unwrap();
        let mov_b = movies_arr
            .iter()
            .find(|m| m["title"].as_str().unwrap().contains("Bravo"))
            .unwrap();
        mov_a_id = mov_a["id"].as_str().unwrap().to_string();
        mov_b_id = mov_b["id"].as_str().unwrap().to_string();
        mov_b_ver = mov_b["versions"][0]["version_id"]
            .as_str()
            .unwrap()
            .to_string();

        let (_, series) = send_request(
            &app,
            "GET",
            "/api/v1/media/series",
            None,
            Some(&super_token),
        )
        .await;
        series_b_id = series.as_array().unwrap()[0]["id"]
            .as_str()
            .unwrap()
            .to_string();

        let (_, photos) = send_request(
            &app,
            "GET",
            "/api/v1/media/photos",
            None,
            Some(&super_token),
        )
        .await;
        photo_b_id = photos
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["title"].as_str().unwrap().contains("Bravo"))
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        // Only SuperAdmin may read/modify ACLs -> HostAdmin must receive 403
        let (status, _) = send_request(
            &app,
            "GET",
            &format!("/api/v1/storage/roots/{root_a_id}/acl"),
            None,
            Some(&host_token),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        let (status, _) = send_request(
            &app,
            "PUT",
            &format!("/api/v1/storage/roots/{root_a_id}/acl"),
            Some(json!({
                "principal_type": "account",
                "principal_id": alice_id,
                "permission": "read_write"
            })),
            Some(&host_token),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // Grant Alice ReadWrite on Root A (no grant on Root B)
        let (status, grant_a) = send_request(
            &app,
            "PUT",
            &format!("/api/v1/storage/roots/{root_a_id}/acl"),
            Some(json!({
                "principal_type": "account",
                "principal_id": alice_id,
                "permission": "read_write"
            })),
            Some(&super_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(grant_a["permission"], "read_write");

        // Grant Bob ReadOnly on Root B (no grant on Root A)
        let (status, grant_b) = send_request(
            &app,
            "PUT",
            &format!("/api/v1/storage/roots/{root_b_id}/acl"),
            Some(json!({
                "principal_type": "account",
                "principal_id": bob_id,
                "permission": "read_only"
            })),
            Some(&super_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(grant_b["permission"], "read_only");

        // Start a streaming session as SuperAdmin on Root B to verify Alice cannot hijack HLS playlist
        let (status, sess_json) = send_request(
            &app,
            "POST",
            "/api/v1/streaming/sessions",
            Some(json!({
                "media_id": mov_b_id,
                "version_id": mov_b_ver,
                "client_profile": ClientDeviceProfile::web_chrome()
            })),
            Some(&super_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        admin_session_id_for_root_b = sess_json["session_id"].as_str().unwrap().to_string();

        let (st, _) = send_request(
            &app,
            "GET",
            &format!("/api/v1/streaming/hls/{admin_session_id_for_root_b}/master.m3u8"),
            None,
            Some(&alice_tok_b1),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }

    // Boot #2: Reopen DB and verify ACL grants + catalog survived and strictly isolate Alice vs Bob
    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state = AppState::new(
            ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&host_seed),
            Some(db),
        )
        .with_session_signing_key(signing_key);
        let _ = state
            .storage_manager
            .load_persisted_roots(&state.device_id())
            .await
            .unwrap();
        let _ = state.hydrate_identity_from_db().await.unwrap();
        let _ = state
            .hydrate_catalog_history_and_audit_from_db()
            .await
            .unwrap();
        let app = build_router(state.clone());

        let (_, alice_login) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(json!({ "username": "alice", "password": "StrongAclPass123!" })),
            None,
        )
        .await;
        let alice_token = alice_login["access_token"].as_str().unwrap().to_string();

        let (_, bob_login) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(json!({ "username": "bob", "password": "StrongAclPass123!" })),
            None,
        )
        .await;
        let bob_token = bob_login["access_token"].as_str().unwrap().to_string();

        let (_, super_login) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(json!({ "username": "acl_super", "password": "StrongAclPass123!" })),
            None,
        )
        .await;
        let super_token = super_login["access_token"].as_str().unwrap().to_string();

        // 1. Storage root listings reveal ONLY granted roots
        let (status, alice_roots) = send_request(
            &app,
            "GET",
            "/api/v1/storage/roots",
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(alice_roots.as_array().unwrap().len(), 1);
        assert_eq!(alice_roots[0]["root_id"], root_a_id);

        let (status, bob_roots) =
            send_request(&app, "GET", "/api/v1/storage/roots", None, Some(&bob_token)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(bob_roots.as_array().unwrap().len(), 1);
        assert_eq!(bob_roots[0]["root_id"], root_b_id);

        // 2. Alice gets 403 on ALL Root B /files/* endpoints
        for (method, path, body) in [
            (
                "GET",
                format!("/api/v1/files/browse?root_id={root_b_id}"),
                None,
            ),
            (
                "GET",
                format!("/api/v1/files/download?root_id={root_b_id}&path=bravo_vault.txt"),
                None,
            ),
            (
                "GET",
                format!("/api/v1/files/metadata?root_id={root_b_id}&path=bravo_vault.txt"),
                None,
            ),
            (
                "GET",
                format!("/api/v1/files/versions?root_id={root_b_id}&path=bravo_vault.txt"),
                None,
            ),
            (
                "GET",
                format!("/api/v1/files/search?root_id={root_b_id}&q=bravo"),
                None,
            ),
            (
                "POST",
                "/api/v1/files/mkdir".to_string(),
                Some(json!({ "root_id": root_b_id, "path": "alice_intrusion" })),
            ),
            (
                "POST",
                "/api/v1/files/upload/init".to_string(),
                Some(json!({ "root_id": root_b_id, "path": "evil.txt", "total_size_bytes": 4 })),
            ),
        ] {
            let (st, _) = send_request(&app, method, &path, body, Some(&alice_token)).await;
            assert_eq!(
                st,
                StatusCode::FORBIDDEN,
                "Alice must receive 403 on {method} {path}"
            );
        }

        // Cross-root /files/search without root_id returns ONLY Root A matches for Alice
        let (status, search_res) = send_request(
            &app,
            "GET",
            "/api/v1/files/search?q=.",
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let search_names: Vec<&str> = search_res["matches"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["name"].as_str())
            .collect();
        assert!(search_names.iter().any(|n| n.contains("alpha_secret")));
        assert!(!search_names.iter().any(|n| n.contains("bravo")));

        // Alice can write inside her ReadWrite Root A
        let (status, _) = send_request(
            &app,
            "POST",
            "/api/v1/files/mkdir",
            Some(json!({ "root_id": root_a_id, "path": "alice_folder" })),
            Some(&alice_token),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);

        // 3. Bob (ReadOnly on Root B) CAN read/download Root B, CANNOT write to Root B (403)
        let (status, _) = send_request(
            &app,
            "GET",
            &format!("/api/v1/files/browse?root_id={root_b_id}"),
            None,
            Some(&bob_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        for (method, path, body) in [
            (
                "POST",
                "/api/v1/files/mkdir",
                Some(json!({ "root_id": root_b_id, "path": "bob_write_blocked" })),
            ),
            (
                "POST",
                "/api/v1/files/upload/init",
                Some(json!({ "root_id": root_b_id, "path": "blocked.txt", "total_size_bytes": 5 })),
            ),
            (
                "DELETE",
                "/api/v1/files/delete",
                Some(json!({ "root_id": root_b_id, "path": "bravo_vault.txt" })),
            ),
            (
                "POST",
                "/api/v1/files/rename",
                Some(
                    json!({ "root_id": root_b_id, "from_path": "bravo_vault.txt", "to_path": "x.txt" }),
                ),
            ),
            (
                "POST",
                "/api/v1/files/copy",
                Some(
                    json!({ "root_id": root_b_id, "from_path": "bravo_vault.txt", "to_path": "x.txt" }),
                ),
            ),
        ] {
            let (st, err) = send_request(&app, method, path, body, Some(&bob_token)).await;
            assert_eq!(
                st,
                StatusCode::FORBIDDEN,
                "Bob ReadOnly must receive 403 on {method} {path}"
            );
            assert_eq!(err["error"]["code"], "ROOT_ACL_READ_ONLY");
        }

        // 4. Zero media leakage across listings, search, details, photos, thumbnails, and favorites
        let (status, alice_movies) = send_request(
            &app,
            "GET",
            "/api/v1/media/movies",
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(alice_movies.as_array().unwrap().len(), 1);
        assert_eq!(alice_movies[0]["id"], mov_a_id);

        let (status, alice_series) = send_request(
            &app,
            "GET",
            "/api/v1/media/series",
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(alice_series.as_array().unwrap().len(), 0);

        let (status, alice_tracks) = send_request(
            &app,
            "GET",
            "/api/v1/media/tracks",
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(alice_tracks.as_array().unwrap().len(), 0);

        let (status, alice_photos) = send_request(
            &app,
            "GET",
            "/api/v1/media/photos",
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(alice_photos.as_array().unwrap().len(), 1);
        assert!(alice_photos[0]["title"].as_str().unwrap().contains("Alpha"));

        let (status, alice_search) = send_request(
            &app,
            "GET",
            "/api/v1/media/search?q=Bravo",
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(alice_search["movies"].as_array().unwrap().is_empty());
        assert!(alice_search["series"].as_array().unwrap().is_empty());
        assert!(alice_search["tracks"].as_array().unwrap().is_empty());
        assert!(alice_search["photos"].as_array().unwrap().is_empty());

        // Direct detail, photo file, thumbnail, and favorite requests for Root B must return 403 to Alice
        for (method, path) in [
            ("GET", format!("/api/v1/media/movies/{mov_b_id}")),
            ("GET", format!("/api/v1/media/series/{series_b_id}")),
            ("GET", format!("/api/v1/media/photos/{photo_b_id}/file")),
            ("GET", format!("/api/v1/media/items/{mov_b_id}/thumbnail")),
            ("POST", format!("/api/v1/media/favorites/{mov_b_id}")),
        ] {
            let (st, _) = send_request(&app, method, &path, None, Some(&alice_token)).await;
            assert_eq!(
                st,
                StatusCode::FORBIDDEN,
                "Alice must receive 403 on Root B media endpoint {method} {path}"
            );
        }

        // Bob CAN read his Root B photo and movie detail
        let (st, _) = send_request(
            &app,
            "GET",
            &format!("/api/v1/media/movies/{mov_b_id}"),
            None,
            Some(&bob_token),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let (st, _) = send_request(
            &app,
            "GET",
            &format!("/api/v1/media/photos/{photo_b_id}/file"),
            None,
            Some(&bob_token),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        // 5. Streaming isolation: Alice receives 403 on Root B session, direct stream, and subtitles
        let (st, _) = send_request(
            &app,
            "POST",
            "/api/v1/streaming/sessions",
            Some(json!({
                "media_id": mov_b_id,
                "version_id": mov_b_ver,
                "client_profile": ClientDeviceProfile::web_chrome()
            })),
            Some(&alice_token),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        let (st, _) = send_request(
            &app,
            "GET",
            &format!("/api/v1/streaming/direct/{mov_b_id}/{mov_b_ver}"),
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        let (st, _) = send_request(
            &app,
            "GET",
            &format!("/api/v1/streaming/subtitles/{mov_b_id}/0"),
            None,
            Some(&alice_token),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        // SuperAdmin still sees everything across both roots
        let (st, super_movies) = send_request(
            &app,
            "GET",
            "/api/v1/media/movies",
            None,
            Some(&super_token),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(super_movies.as_array().unwrap().len(), 2);

        // Audit chain remains valid after ACL changes
        let (st, verify) = send_request(
            &app,
            "POST",
            "/api/v1/admin/audit/verify",
            None,
            Some(&super_token),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(verify["is_valid"], true);
    }

    let _ = fs::remove_dir_all(&temp_dir);
}
