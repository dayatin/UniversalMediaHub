//! End-to-end integration tests verifying unified `StorageBackend` dispatch (`LocalFsBackend` +
//! `OpenDalBackend`) across `/api/v1/files/*` routes (`Subphase 1.1.1`, `GAP-01`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    response::IntoResponse,
    routing::any,
};
use http_body_util::BodyExt;
use rand::RngCore;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tower::ServiceExt;
use umh_api::{build_router, ApiServerConfig, AppState};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_identity::AccountRole;
use umh_storage::{db::SqliteDb, EnrollRootRequest};

#[derive(Default)]
struct InMemoryDavState {
    dirs: BTreeSet<String>,
    files: BTreeMap<String, Vec<u8>>,
}

impl InMemoryDavState {
    fn new() -> Self {
        let mut dirs = BTreeSet::new();
        dirs.insert("/".to_string());
        Self {
            dirs,
            files: BTreeMap::new(),
        }
    }

    fn normalize_path(raw: &str) -> String {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed == "/" {
            return "/".to_string();
        }
        let no_trailing = trimmed.trim_end_matches('/');
        if no_trailing.starts_with('/') {
            no_trailing.to_string()
        } else {
            format!("/{no_trailing}")
        }
    }

    fn ensure_parents(&mut self, path: &str) {
        let mut current = String::new();
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        if parts.len() <= 1 {
            return;
        }
        for seg in &parts[..parts.len() - 1] {
            if seg.is_empty() {
                continue;
            }
            current.push('/');
            current.push_str(seg);
            self.dirs.insert(current.clone());
        }
    }
}

fn dav_response_xml(href: &str, is_dir: bool, len: usize) -> String {
    if is_dir {
        let dir_href = if href.ends_with('/') {
            href.to_string()
        } else {
            format!("{href}/")
        };
        format!(
            "<D:response><D:href>{dir_href}</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"
        )
    } else {
        format!(
            "<D:response><D:href>{href}</D:href><D:propstat><D:prop><D:resourcetype/><D:getcontentlength>{len}</D:getcontentlength></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"
        )
    }
}

/// Spawns a stateful in-memory WebDAV server supporting PROPFIND, GET (+ Range), HEAD, PUT,
/// MKCOL, COPY, MOVE, and DELETE so Apache OpenDAL exercises real HTTP I/O without external infra.
async fn spawn_stateful_webdav() -> String {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stateful webdav");
    let addr = listener.local_addr().expect("local addr");
    let store = Arc::new(Mutex::new(InMemoryDavState::new()));

    let app = axum::Router::new().fallback(any(move |req: Request<Body>| {
        let store = Arc::clone(&store);
        async move {
            let auth = req
                .headers()
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if auth.is_empty() {
                return (StatusCode::UNAUTHORIZED, "missing auth").into_response();
            }

            let method = req.method().as_str().to_string();
            let raw_path = req.uri().path().to_string();
            let norm = InMemoryDavState::normalize_path(&raw_path);
            let depth = req
                .headers()
                .get("depth")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("0")
                .to_string();
            let range_hdr = req
                .headers()
                .get(header::RANGE)
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);
            let dest_hdr = req
                .headers()
                .get("destination")
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);

            match method.as_str() {
                "PROPFIND" => {
                    let guard = store.lock().expect("lock dav");
                    let mut responses = Vec::new();
                    if let Some(bytes) = guard.files.get(&norm) {
                        responses.push(dav_response_xml(&norm, false, bytes.len()));
                    } else if guard.dirs.contains(&norm) {
                        responses.push(dav_response_xml(&norm, true, 0));
                        if depth != "0" {
                            let prefix = if norm == "/" {
                                "/".to_string()
                            } else {
                                format!("{norm}/")
                            };
                            for d in &guard.dirs {
                                if d == &norm || !d.starts_with(&prefix) {
                                    continue;
                                }
                                let rem = &d[prefix.len()..];
                                if !rem.contains('/') && !rem.is_empty() {
                                    responses.push(dav_response_xml(d, true, 0));
                                }
                            }
                            for (f, data) in &guard.files {
                                if !f.starts_with(&prefix) {
                                    continue;
                                }
                                let rem = &f[prefix.len()..];
                                if !rem.contains('/') && !rem.is_empty() {
                                    responses.push(dav_response_xml(f, false, data.len()));
                                }
                            }
                        }
                    } else {
                        return StatusCode::NOT_FOUND.into_response();
                    }

                    let xml = format!(
                        r#"<?xml version="1.0" encoding="utf-8"?><D:multistatus xmlns:D="DAV:">{}</D:multistatus>"#,
                        responses.join("")
                    );
                    (
                        StatusCode::MULTI_STATUS,
                        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
                        xml,
                    )
                        .into_response()
                }
                "MKCOL" => {
                    let mut guard = store.lock().expect("lock dav");
                    guard.ensure_parents(&norm);
                    guard.dirs.insert(norm);
                    StatusCode::CREATED.into_response()
                }
                "PUT" => {
                    let body = req
                        .into_body()
                        .collect()
                        .await
                        .expect("collect put body")
                        .to_bytes()
                        .to_vec();
                    let mut guard = store.lock().expect("lock dav");
                    guard.ensure_parents(&norm);
                    guard.files.insert(norm, body);
                    StatusCode::CREATED.into_response()
                }
                "GET" | "HEAD" => {
                    let guard = store.lock().expect("lock dav");
                    let Some(data) = guard.files.get(&norm) else {
                        return StatusCode::NOT_FOUND.into_response();
                    };
                    if method == "HEAD" {
                        return (
                            StatusCode::OK,
                            [(header::CONTENT_LENGTH, data.len().to_string())],
                            Body::empty(),
                        )
                            .into_response();
                    }
                    if let Some(range) = range_hdr.and_then(|r| r.strip_prefix("bytes=").map(ToOwned::to_owned)) {
                        let parts: Vec<&str> = range.split('-').collect();
                        if parts.len() == 2 {
                            let start: usize = parts[0].parse().unwrap_or(0);
                            let end: usize = if parts[1].is_empty() {
                                data.len().saturating_sub(1)
                            } else {
                                parts[1]
                                    .parse::<usize>()
                                    .unwrap_or(data.len().saturating_sub(1))
                                    .min(data.len().saturating_sub(1))
                            };
                            if start <= end && start < data.len() {
                                let slice = data[start..=end].to_vec();
                                let cr = format!("bytes {start}-{end}/{}", data.len());
                                return (
                                    StatusCode::PARTIAL_CONTENT,
                                    [
                                        (header::CONTENT_RANGE, cr),
                                        (header::CONTENT_LENGTH, slice.len().to_string()),
                                    ],
                                    slice,
                                )
                                    .into_response();
                            }
                        }
                    }
                    (
                        StatusCode::OK,
                        [(header::CONTENT_LENGTH, data.len().to_string())],
                        data.clone(),
                    )
                        .into_response()
                }
                "COPY" | "MOVE" => {
                    let Some(dest_url) = dest_hdr else {
                        return StatusCode::BAD_REQUEST.into_response();
                    };
                    let dest_path = dest_url
                        .split("://")
                        .nth(1)
                        .and_then(|after| after.find('/').map(|idx| &after[idx..]))
                        .unwrap_or(&dest_url);
                    let dst_norm = InMemoryDavState::normalize_path(dest_path);
                    let mut guard = store.lock().expect("lock dav");
                    let Some(data) = guard.files.get(&norm).cloned() else {
                        return StatusCode::NOT_FOUND.into_response();
                    };
                    guard.ensure_parents(&dst_norm);
                    guard.files.insert(dst_norm, data);
                    if method == "MOVE" {
                        guard.files.remove(&norm);
                    }
                    StatusCode::CREATED.into_response()
                }
                "DELETE" => {
                    let mut guard = store.lock().expect("lock dav");
                    guard.files.remove(&norm);
                    guard.dirs.remove(&norm);
                    let prefix = format!("{norm}/");
                    guard.files.retain(|k, _| !k.starts_with(&prefix));
                    guard.dirs.retain(|k| !k.starts_with(&prefix));
                    StatusCode::NO_CONTENT.into_response()
                }
                _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
            }
        }
    }));

    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn unified_storage_backend_serves_local_fs_and_opendal_cloud_roots_end_to_end() {
    let mut suffix = [0u8; 4];
    rand::rngs::OsRng.fill_bytes(&mut suffix);
    let tmp_base = std::env::temp_dir().join(format!(
        "umh_unified_backend_{}_{}",
        std::process::id(),
        hex::encode(suffix)
    ));
    let local_root_dir = tmp_base.join("local_media");
    std::fs::create_dir_all(&local_root_dir).expect("mkdir local root");

    let payload = b"Universal Media Hub unified StorageBackend payload 0123456789!";
    let expected_blake3 = hex::encode(blake3::hash(payload).as_bytes());
    std::fs::write(local_root_dir.join("sample.txt"), payload).expect("write sample.txt");

    let db = SqliteDb::open_and_migrate(tmp_base.join("umh.db"))
        .await
        .expect("open sqlite db");
    let keypair = DeviceIdentityKeypair::generate();
    let state = AppState::new(ApiServerConfig::default(), keypair, Some(db));

    let admin = state
        .account_manager
        .create_account(
            "unified_admin",
            "StrongUnifiedPass!123",
            AccountRole::HostAdmin,
        )
        .expect("create admin");
    let token = state
        .session_token_manager
        .create_session(&admin.id, None, "dev_unified_1", admin.role)
        .expect("issue token")
        .access_token;

    // 1. Enroll LocalFs root
    let host_device_id = state.device_id();
    let local_root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Local Test Root".to_string(),
                path: local_root_dir.to_string_lossy().to_string(),
                storage_class: None,
                access_mode: None,
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            &host_device_id,
        )
        .await
        .expect("enroll local root");

    let app = build_router(state);

    // 2. Verify LocalFs root containment rejects traversal
    let trav_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/files/download?root_id={}&path=/../../etc/passwd",
                    local_root.root_id
                ))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build traversal req"),
        )
        .await
        .expect("exec traversal req");
    assert!(
        trav_res.status() == StatusCode::BAD_REQUEST || trav_res.status() == StatusCode::FORBIDDEN,
        "Expected path traversal rejection, got {}",
        trav_res.status()
    );

    // 3. Enroll OpenDAL WebDAV cloud root via real API
    let dav_url = spawn_stateful_webdav().await;
    let create_cloud_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/storage/cloud-roots")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Unified WebDAV Cloud",
                        "access_mode": "ReadWrite",
                        "probe_before_save": true,
                        "credentials": {
                            "provider": "web_dav",
                            "endpoint": dav_url,
                            "username": "umh",
                            "password": "secret-password",
                            "root": "/"
                        }
                    })
                    .to_string(),
                ))
                .expect("build create cloud root req"),
        )
        .await
        .expect("exec create cloud root");
    assert_eq!(create_cloud_res.status(), StatusCode::CREATED);
    let cloud_body = create_cloud_res
        .into_body()
        .collect()
        .await
        .expect("collect cloud body")
        .to_bytes();
    let cloud_json: Value = serde_json::from_slice(&cloud_body).expect("parse cloud json");
    let cloud_root_id = cloud_json["root_id"]
        .as_str()
        .expect("cloud root_id")
        .to_string();

    // 4. Create directory on OpenDAL cloud root via /api/v1/files/mkdir
    let mkdir_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/files/mkdir")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "root_id": cloud_root_id,
                        "path": "/archive",
                        "recursive": true
                    })
                    .to_string(),
                ))
                .expect("build mkdir req"),
        )
        .await
        .expect("exec mkdir req");
    assert_eq!(mkdir_res.status(), StatusCode::CREATED);

    // 5. Cross-backend Transfer: LocalFs -> OpenDAL Cloud root
    let transfer_to_cloud = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/files/transfer")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "source_root_id": local_root.root_id,
                        "source_path": "/sample.txt",
                        "dest_root_id": cloud_root_id,
                        "dest_path": "/archive/sample.txt",
                        "mode": "copy"
                    })
                    .to_string(),
                ))
                .expect("build transfer req"),
        )
        .await
        .expect("exec transfer req");
    assert_eq!(transfer_to_cloud.status(), StatusCode::OK);

    // 6. Browse OpenDAL cloud root directory
    let browse_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/files/browse?root_id={cloud_root_id}&path=/archive"
                ))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build browse req"),
        )
        .await
        .expect("exec browse req");
    assert_eq!(browse_res.status(), StatusCode::OK);
    let browse_json: Value = serde_json::from_slice(
        &browse_res
            .into_body()
            .collect()
            .await
            .expect("collect browse")
            .to_bytes(),
    )
    .expect("parse browse");
    assert_eq!(browse_json["total_count"], 1);
    assert_eq!(browse_json["entries"][0]["name"], "sample.txt");

    // 7. Metadata + BLAKE3 on OpenDAL cloud root
    let meta_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/files/metadata?root_id={cloud_root_id}&path=/archive/sample.txt"
                ))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build meta req"),
        )
        .await
        .expect("exec meta req");
    assert_eq!(meta_res.status(), StatusCode::OK);
    let meta_json: Value = serde_json::from_slice(
        &meta_res
            .into_body()
            .collect()
            .await
            .expect("collect meta")
            .to_bytes(),
    )
    .expect("parse meta");
    assert_eq!(meta_json["size_bytes"], payload.len() as u64);
    assert_eq!(meta_json["blake3_hex"], expected_blake3);

    // 8. Download HTTP 206 Partial Content byte-range from OpenDAL cloud root
    let range_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/files/download?root_id={cloud_root_id}&path=/archive/sample.txt"
                ))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::RANGE, "bytes=0-18")
                .body(Body::empty())
                .expect("build range req"),
        )
        .await
        .expect("exec range req");
    assert_eq!(range_res.status(), StatusCode::PARTIAL_CONTENT);
    let range_bytes = range_res
        .into_body()
        .collect()
        .await
        .expect("collect range")
        .to_bytes();
    assert_eq!(&range_bytes[..], &payload[0..=18]);

    // 9. Copy & Rename inside OpenDAL cloud root
    let copy_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/files/copy")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "root_id": cloud_root_id,
                        "from_path": "/archive/sample.txt",
                        "to_path": "/archive/sample_copy.txt"
                    })
                    .to_string(),
                ))
                .expect("build copy req"),
        )
        .await
        .expect("exec copy req");
    assert_eq!(copy_res.status(), StatusCode::OK);

    let rename_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/files/rename")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "root_id": cloud_root_id,
                        "from_path": "/archive/sample_copy.txt",
                        "to_path": "/archive/renamed.txt"
                    })
                    .to_string(),
                ))
                .expect("build rename req"),
        )
        .await
        .expect("exec rename req");
    assert_eq!(rename_res.status(), StatusCode::OK);

    // 10. Search across OpenDAL cloud root via /api/v1/files/search
    let search_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/files/search?root_id={cloud_root_id}&q=renamed"
                ))
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .expect("build search req"),
        )
        .await
        .expect("exec search req");
    assert_eq!(search_res.status(), StatusCode::OK);
    let search_json: Value = serde_json::from_slice(
        &search_res
            .into_body()
            .collect()
            .await
            .expect("collect search")
            .to_bytes(),
    )
    .expect("parse search");
    assert_eq!(search_json["total_matches"], 1);
    assert_eq!(search_json["matches"][0]["path"], "/archive/renamed.txt");

    // 11. Cross-backend Transfer: OpenDAL Cloud -> LocalFs and verify exact bytes
    let transfer_to_local = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/files/transfer")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "source_root_id": cloud_root_id,
                        "source_path": "/archive/renamed.txt",
                        "dest_root_id": local_root.root_id,
                        "dest_path": "/roundtrip.txt",
                        "mode": "copy"
                    })
                    .to_string(),
                ))
                .expect("build transfer back req"),
        )
        .await
        .expect("exec transfer back req");
    assert_eq!(transfer_to_local.status(), StatusCode::OK);
    let roundtrip_bytes =
        std::fs::read(local_root_dir.join("roundtrip.txt")).expect("read roundtrip.txt");
    assert_eq!(roundtrip_bytes, payload);

    // 12. Delete from OpenDAL cloud root
    let del_res = app
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/v1/files/delete")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "root_id": cloud_root_id,
                        "path": "/archive/renamed.txt"
                    })
                    .to_string(),
                ))
                .expect("build delete req"),
        )
        .await
        .expect("exec delete req");
    assert_eq!(del_res.status(), StatusCode::OK);

    let _ = std::fs::remove_dir_all(&tmp_base);
}
