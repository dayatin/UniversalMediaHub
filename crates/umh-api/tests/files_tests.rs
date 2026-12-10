//! Integration test suite for Remote File Access & Storage Studio VFS endpoints (`FR-FIL-001`..`008`, `FR-STR-001`..`007`, `FR-IAM-008`, `AMB-03`).

use axum::{
    body::{Body, Bytes},
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_identity::AccountRole;
use umh_storage::{manager::EnrollRootRequest, StorageAccessMode, StorageClass};

static TEST_DIR_COUNTER: AtomicUsize = AtomicUsize::new(1);

fn unique_temp_dir() -> PathBuf {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("umh_api_files_test_{}_{}", std::process::id(), id));
    let _ = fs::create_dir_all(&path);
    path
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

async fn send_raw_request(
    app: &Router,
    method: &str,
    uri: &str,
    headers: Vec<(&'static str, String)>,
    body: Option<Vec<u8>>,
    token: Option<&str>,
) -> (StatusCode, HeaderMap, Bytes) {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }

    for (k, v) in headers {
        builder = builder.header(k, v);
    }

    let body = if let Some(b) = body {
        Body::from(b)
    } else {
        Body::empty()
    };

    let req = builder.body(body).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, headers, bytes)
}

fn create_auth_token(state: &AppState, username: &str, role: AccountRole) -> String {
    let acc = state
        .account_manager
        .create_account(username, "SuperSecurePass123!", role)
        .expect("account created");

    let pair = state
        .session_token_manager
        .create_session(&acc.id, None, "test_file_client", role)
        .expect("session created");

    pair.access_token
}

#[tokio::test]
async fn test_browse_directory_and_traversal_firewall() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "admin_browser", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    let temp_dir = unique_temp_dir();
    let subfolder = temp_dir.join("documents");
    fs::create_dir_all(&subfolder).unwrap();
    fs::write(temp_dir.join("readme.txt"), b"Hello UMH").unwrap();
    fs::write(subfolder.join("report.pdf"), b"PDF Content").unwrap();

    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Main Browse Vault".into(),
                path: temp_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(true),
            },
            "host_local",
        )
        .await
        .expect("root enrolled");

    // 1. Unauthenticated request -> 401 Unauthorized
    let (status, _) = send_request(
        &app,
        "GET",
        &format!("/api/v1/files/browse?root_id={}&path=/", root.root_id),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 2. Browse root "/"
    let (status, body) = send_request(
        &app,
        "GET",
        &format!("/api/v1/files/browse?root_id={}&path=/", root.root_id),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["root_id"], root.root_id);
    assert_eq!(body["current_path"], "/");
    assert_eq!(body["parent_path"], Value::Null);
    assert_eq!(body["total_count"], 2);

    // Sorted directories first ("documents"), then files ("readme.txt")
    let entries = body["entries"].as_array().expect("entries array");
    assert_eq!(entries[0]["name"], "documents");
    assert_eq!(entries[0]["file_type"], "directory");
    assert_eq!(entries[1]["name"], "readme.txt");
    assert_eq!(entries[1]["file_type"], "file");
    assert_eq!(entries[1]["size_bytes"], 9);

    // 3. Browse subfolder "/documents"
    let (status, sub_body) = send_request(
        &app,
        "GET",
        &format!(
            "/api/v1/files/browse?root_id={}&path=/documents",
            root.root_id
        ),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sub_body["current_path"], "/documents");
    assert_eq!(sub_body["parent_path"], "/");
    let sub_entries = sub_body["entries"].as_array().unwrap();
    assert_eq!(sub_entries.len(), 1);
    assert_eq!(sub_entries[0]["name"], "report.pdf");

    // 4. Directory Traversal Firewall Enforcement (`ADR-003`, `NFR-SEC-001`)
    let (status, err_body) = send_request(
        &app,
        "GET",
        &format!(
            "/api/v1/files/browse?root_id={}&path=/../../windows",
            root.root_id
        ),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(err_body["error"]["code"], "PATH_TRAVERSAL_REJECTED");

    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_file_metadata_and_blake3_checksum() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "meta_user", AccountRole::StandardUser);
    let app = build_router(state.clone());

    let temp_dir = unique_temp_dir();
    let test_data = b"Cryptographic BLAKE3 verification payload 1234567890";
    fs::write(temp_dir.join("crypto.bin"), test_data).unwrap();

    let expected_hash = hex::encode(blake3::hash(test_data).as_bytes());

    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Meta Vault".into(),
                path: temp_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .expect("root enrolled");

    // Inspect metadata
    let (status, body) = send_request(
        &app,
        "GET",
        &format!(
            "/api/v1/files/metadata?root_id={}&path=/crypto.bin",
            root.root_id
        ),
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "crypto.bin");
    assert_eq!(body["file_type"], "file");
    assert_eq!(body["size_bytes"], test_data.len() as u64);
    assert_eq!(body["blake3_hex"], expected_hash);
    assert_eq!(body["is_readonly"], false);

    // Nonexistent file -> 404
    let (status, err_body) = send_request(
        &app,
        "GET",
        &format!(
            "/api/v1/files/metadata?root_id={}&path=/nonexistent.bin",
            root.root_id
        ),
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(err_body["error"]["code"], "RESOURCE_NOT_FOUND");

    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_file_download_full_and_byte_range_http_206() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "download_user", AccountRole::StandardUser);
    let app = build_router(state.clone());

    let temp_dir = unique_temp_dir();
    let content: Vec<u8> = (0..100u8).collect();
    fs::write(temp_dir.join("sample.dat"), &content).unwrap();

    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Download Vault".into(),
                path: temp_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .expect("root enrolled");

    let download_uri = format!(
        "/api/v1/files/download?root_id={}&path=/sample.dat",
        root.root_id
    );

    // 1. Full download: HTTP 200 OK
    let (status, headers, body) =
        send_raw_request(&app, "GET", &download_uri, vec![], None, Some(&token)).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get(header::CONTENT_LENGTH).unwrap(), "100");
    assert_eq!(
        headers.get(header::CONTENT_DISPOSITION).unwrap(),
        "attachment; filename=\"sample.dat\""
    );
    assert_eq!(body.as_ref(), content.as_slice());

    // 2. Explicit range download: bytes=10-29 -> HTTP 206 Partial Content
    let (status, headers, body) = send_raw_request(
        &app,
        "GET",
        &download_uri,
        vec![(header::RANGE.as_str(), "bytes=10-29".to_string())],
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        headers.get(header::CONTENT_RANGE).unwrap(),
        "bytes 10-29/100"
    );
    assert_eq!(headers.get(header::CONTENT_LENGTH).unwrap(), "20");
    assert_eq!(body.as_ref(), &content[10..=29]);

    // 3. Suffix range download: bytes=90- -> HTTP 206 Partial Content
    let (status, headers, body) = send_raw_request(
        &app,
        "GET",
        &download_uri,
        vec![(header::RANGE.as_str(), "bytes=90-".to_string())],
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        headers.get(header::CONTENT_RANGE).unwrap(),
        "bytes 90-99/100"
    );
    assert_eq!(headers.get(header::CONTENT_LENGTH).unwrap(), "10");
    assert_eq!(body.as_ref(), &content[90..=99]);

    // 4. Out of bounds range: bytes=200-300 -> HTTP 416 Range Not Satisfiable
    let (status, headers, body) = send_raw_request(
        &app,
        "GET",
        &download_uri,
        vec![(header::RANGE.as_str(), "bytes=200-300".to_string())],
        None,
        Some(&token),
    )
    .await;

    assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(headers.get(header::CONTENT_RANGE).unwrap(), "bytes */100");
    assert!(body.is_empty());

    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_chunked_upload_staging_and_atomic_commit() {
    let state = AppState::test_state();
    let guest_token = create_auth_token(&state, "guest_uploader", AccountRole::GuestUser);
    let user_token = create_auth_token(&state, "active_uploader", AccountRole::StandardUser);
    let app = build_router(state.clone());

    let temp_dir = unique_temp_dir();
    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Upload Vault".into(),
                path: temp_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: Some(10_000_000),
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .expect("root enrolled");

    let chunk_a = b"First 5 bytes";
    let chunk_b = b"Second 6 bytes!";
    let mut total_payload = Vec::new();
    total_payload.extend_from_slice(chunk_a);
    total_payload.extend_from_slice(chunk_b);

    let total_size = total_payload.len() as u64;
    let expected_hash = hex::encode(blake3::hash(&total_payload).as_bytes());

    // 1. Guest user denied upload initiation (`FR-IAM-008`)
    let init_payload = json!({
        "root_id": root.root_id,
        "path": "/uploads/destination.bin",
        "total_size_bytes": total_size,
        "expected_blake3": expected_hash,
        "chunk_size_bytes": 1024 * 1024,
    });

    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/files/upload/init",
        Some(init_payload.clone()),
        Some(&guest_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(err_body["error"]["code"], "GUEST_UPLOAD_PROHIBITED");

    // 2. Standard user initiates upload session
    let (status, init_body) = send_request(
        &app,
        "POST",
        "/api/v1/files/upload/init",
        Some(init_payload),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let upload_id = init_body["upload_id"]
        .as_str()
        .expect("upload_id")
        .to_string();
    assert_eq!(init_body["total_size_bytes"], total_size);

    // 3. Upload chunk 0
    let chunk_0_uri = format!("/api/v1/files/upload/{upload_id}/chunk/0?offset=0");
    let (status, _, body) = send_raw_request(
        &app,
        "PUT",
        &chunk_0_uri,
        vec![(
            header::CONTENT_TYPE.as_str(),
            "application/octet-stream".to_string(),
        )],
        Some(chunk_a.to_vec()),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let chunk_0_resp: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(chunk_0_resp["bytes_written"], chunk_a.len());
    assert_eq!(chunk_0_resp["current_total_bytes"], chunk_a.len() as u64);

    // 4. Upload chunk 1
    let chunk_1_uri = format!(
        "/api/v1/files/upload/{upload_id}/chunk/1?offset={}",
        chunk_a.len()
    );
    let (status, _, body) = send_raw_request(
        &app,
        "PUT",
        &chunk_1_uri,
        vec![(
            header::CONTENT_TYPE.as_str(),
            "application/octet-stream".to_string(),
        )],
        Some(chunk_b.to_vec()),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let chunk_1_resp: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(chunk_1_resp["bytes_written"], chunk_b.len());
    assert_eq!(chunk_1_resp["current_total_bytes"], total_size);

    // 5. Commit upload atomically
    let commit_uri = format!("/api/v1/files/upload/{upload_id}/commit");
    let (status, commit_body) =
        send_request(&app, "POST", &commit_uri, None, Some(&user_token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(commit_body["path"], "/uploads/destination.bin");
    assert_eq!(commit_body["size_bytes"], total_size);
    assert_eq!(commit_body["blake3_hex"], expected_hash);

    // Verify physical file on disk
    let final_path = temp_dir.join("uploads").join("destination.bin");
    assert!(final_path.exists());
    let on_disk_bytes = fs::read(&final_path).unwrap();
    assert_eq!(on_disk_bytes, total_payload);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_upload_abort_lifecycle() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "abort_user", AccountRole::StandardUser);
    let app = build_router(state.clone());

    let temp_dir = unique_temp_dir();
    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Abort Vault".into(),
                path: temp_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .expect("root enrolled");

    // 1. Init upload
    let (status, init_body) = send_request(
        &app,
        "POST",
        "/api/v1/files/upload/init",
        Some(json!({
            "root_id": root.root_id,
            "path": "/scratch/abandoned.dat",
            "total_size_bytes": 1000,
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let upload_id = init_body["upload_id"].as_str().unwrap();

    // 2. Abort upload session
    let abort_uri = format!("/api/v1/files/upload/{upload_id}");
    let (status, abort_body) = send_request(&app, "DELETE", &abort_uri, None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(abort_body["status"], "aborted");
    assert_eq!(abort_body["upload_id"], upload_id);

    // 3. Attempt to commit aborted session -> 404 Not Found
    let (status, err_body) = send_request(
        &app,
        "POST",
        &format!("/api/v1/files/upload/{upload_id}/commit"),
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(err_body["error"]["code"], "NOT_FOUND");

    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_file_mutations_mkdir_rename_delete_copy() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "mutation_user", AccountRole::StandardUser);
    let app = build_router(state.clone());

    let temp_dir = unique_temp_dir();
    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Mutation Vault".into(),
                path: temp_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .expect("root enrolled");

    // 1. Create directory /projects/rust
    let (status, mkdir_body) = send_request(
        &app,
        "POST",
        "/api/v1/files/mkdir",
        Some(json!({
            "root_id": root.root_id,
            "path": "/projects/rust",
            "recursive": true
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(mkdir_body["status"], "created");

    // Write a physical file inside
    fs::write(
        temp_dir.join("projects").join("rust").join("main.rs"),
        b"fn main() {}",
    )
    .unwrap();

    // 2. Copy file to /projects/rust/main_backup.rs
    let (status, copy_body) = send_request(
        &app,
        "POST",
        "/api/v1/files/copy",
        Some(json!({
            "root_id": root.root_id,
            "from_path": "/projects/rust/main.rs",
            "to_path": "/projects/rust/main_backup.rs"
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(copy_body["status"], "copied");
    assert!(temp_dir
        .join("projects")
        .join("rust")
        .join("main_backup.rs")
        .exists());

    // 3. Rename file to /projects/rust/renamed.rs
    let (status, rename_body) = send_request(
        &app,
        "POST",
        "/api/v1/files/rename",
        Some(json!({
            "root_id": root.root_id,
            "from_path": "/projects/rust/main_backup.rs",
            "to_path": "/projects/rust/renamed.rs"
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rename_body["status"], "renamed");
    assert!(!temp_dir
        .join("projects")
        .join("rust")
        .join("main_backup.rs")
        .exists());
    assert!(temp_dir
        .join("projects")
        .join("rust")
        .join("renamed.rs")
        .exists());

    // 4. Delete file
    let (status, del_body) = send_request(
        &app,
        "DELETE",
        "/api/v1/files/delete",
        Some(json!({
            "root_id": root.root_id,
            "path": "/projects/rust/renamed.rs"
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(del_body["status"], "deleted");
    assert!(!temp_dir
        .join("projects")
        .join("rust")
        .join("renamed.rs")
        .exists());

    // 5. Delete directory recursively
    let (status, del_dir_body) = send_request(
        &app,
        "DELETE",
        "/api/v1/files/delete",
        Some(json!({
            "root_id": root.root_id,
            "path": "/projects",
            "recursive": true
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(del_dir_body["status"], "deleted");
    assert!(!temp_dir.join("projects").exists());

    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_file_versioning_and_restore() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "version_user", AccountRole::StandardUser);
    let app = build_router(state.clone());

    let temp_dir = unique_temp_dir();
    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Versioned Vault".into(),
                path: temp_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(true),
            },
            "host_local",
        )
        .await
        .expect("root enrolled");

    let doc_v1 = b"Initial document content version 1.0";
    let doc_v2 = b"Overwritten updated document content version 2.0";

    // Commit v1
    let (status, init_1) = send_request(
        &app,
        "POST",
        "/api/v1/files/upload/init",
        Some(json!({
            "root_id": root.root_id,
            "path": "/doc.txt",
            "total_size_bytes": doc_v1.len(),
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let upl_1 = init_1["upload_id"].as_str().unwrap();

    let _ = send_raw_request(
        &app,
        "PUT",
        &format!("/api/v1/files/upload/{upl_1}/chunk/0?offset=0"),
        vec![],
        Some(doc_v1.to_vec()),
        Some(&token),
    )
    .await;

    let _ = send_request(
        &app,
        "POST",
        &format!("/api/v1/files/upload/{upl_1}/commit"),
        None,
        Some(&token),
    )
    .await;

    // Small delay to ensure timestamp difference for version archive
    tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

    // Commit v2 (overwriting v1, triggering automatic archival to .umh-versions)
    let (status, init_2) = send_request(
        &app,
        "POST",
        "/api/v1/files/upload/init",
        Some(json!({
            "root_id": root.root_id,
            "path": "/doc.txt",
            "total_size_bytes": doc_v2.len(),
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let upl_2 = init_2["upload_id"].as_str().unwrap();

    let _ = send_raw_request(
        &app,
        "PUT",
        &format!("/api/v1/files/upload/{upl_2}/chunk/0?offset=0"),
        vec![],
        Some(doc_v2.to_vec()),
        Some(&token),
    )
    .await;

    let _ = send_request(
        &app,
        "POST",
        &format!("/api/v1/files/upload/{upl_2}/commit"),
        None,
        Some(&token),
    )
    .await;

    // 1. Query historical versions (`AMB-03`)
    let (status, versions_body) = send_request(
        &app,
        "GET",
        &format!(
            "/api/v1/files/versions?root_id={}&path=/doc.txt",
            root.root_id
        ),
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let versions = versions_body.as_array().expect("versions list");
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0]["size_bytes"], doc_v1.len());
    let archived_ts = versions[0]["version_timestamp_ms"].as_u64().unwrap();

    // 2. Restore historical version 1
    let (status, restore_body) = send_request(
        &app,
        "POST",
        "/api/v1/files/versions/restore",
        Some(json!({
            "root_id": root.root_id,
            "path": "/doc.txt",
            "version_timestamp_ms": archived_ts
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(restore_body["status"], "restored");

    // 3. Verify file content reverted back to v1
    let (_, _, restored_bytes) = send_raw_request(
        &app,
        "GET",
        &format!(
            "/api/v1/files/download?root_id={}&path=/doc.txt",
            root.root_id
        ),
        vec![],
        None,
        Some(&token),
    )
    .await;
    assert_eq!(restored_bytes.as_ref(), doc_v1.as_slice());

    let _ = fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_cross_root_file_search() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "search_user", AccountRole::StandardUser);
    let app = build_router(state.clone());

    let temp_a = unique_temp_dir();
    let temp_b = unique_temp_dir();

    fs::create_dir_all(temp_a.join("movies")).unwrap();
    fs::create_dir_all(temp_a.join("docs")).unwrap();
    fs::create_dir_all(temp_b.join("movies")).unwrap();
    fs::create_dir_all(temp_b.join("photos")).unwrap();

    fs::write(temp_a.join("movies").join("Inception.2010.mp4"), b"video1").unwrap();
    fs::write(temp_a.join("docs").join("notes.txt"), b"notes").unwrap();
    fs::write(
        temp_b.join("movies").join("Interstellar.2014.mp4"),
        b"video2",
    )
    .unwrap();
    fs::write(temp_b.join("photos").join("holiday.jpg"), b"photo").unwrap();

    let _root_a = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Root Alpha".into(),
                path: temp_a.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .expect("root a enrolled");

    let root_b = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Root Beta".into(),
                path: temp_b.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .expect("root b enrolled");

    // 1. Search by name across all roots: "Incep"
    let (status, res) = send_request(
        &app,
        "GET",
        "/api/v1/files/search?q=Incep",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(res["total_matches"], 1);
    assert_eq!(res["matches"][0]["name"], "Inception.2010.mp4");

    // 2. Search by extension: mp4 across all roots
    let (status, res) = send_request(
        &app,
        "GET",
        "/api/v1/files/search?q=&extension=mp4",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(res["total_matches"], 2);

    // 3. Search restricted to Root Beta only
    let (status, res) = send_request(
        &app,
        "GET",
        &format!(
            "/api/v1/files/search?q=&root_id={}&extension=mp4",
            root_b.root_id
        ),
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(res["total_matches"], 1);
    assert_eq!(res["total_matches"], 1);
    assert_eq!(res["matches"][0]["name"], "Interstellar.2014.mp4");

    let _ = fs::remove_dir_all(&temp_a);
    let _ = fs::remove_dir_all(&temp_b);
}

#[tokio::test]
async fn test_subphase_5_1_1_cross_root_transfer_containment_readonly_and_acl() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "transfer_admin", AccountRole::SuperAdmin);
    let guest_token = create_auth_token(&state, "transfer_guest", AccountRole::GuestUser);
    let alice_acc = state
        .account_manager
        .create_account(
            "alice_acl",
            "SuperSecurePass123!",
            AccountRole::StandardUser,
        )
        .unwrap();
    let alice_token = state
        .session_token_manager
        .create_session(&alice_acc.id, None, "dev_alice", AccountRole::StandardUser)
        .unwrap()
        .access_token;

    let app = build_router(state.clone());

    let root_a_dir = unique_temp_dir();
    let root_b_dir = unique_temp_dir();
    let root_ro_dir = unique_temp_dir();
    fs::create_dir_all(root_a_dir.join("docs")).unwrap();
    fs::write(
        root_a_dir.join("docs").join("plan.md"),
        b"# Roadmap\n- Step 1",
    )
    .unwrap();
    fs::write(
        root_a_dir.join("notes.txt"),
        b"Cross root copy/move payload",
    )
    .unwrap();
    fs::write(root_ro_dir.join("locked.pdf"), b"%PDF-1.4\n1 0 obj").unwrap();

    let root_a = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Source RW".into(),
                path: root_a_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .unwrap();

    let root_b = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Dest RW".into(),
                path: root_b_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .unwrap();

    let root_ro = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Vault RO".into(),
                path: root_ro_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadOnly),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_local",
        )
        .await
        .unwrap();

    // 1. Cross-root COPY of a directory tree (root_a:/docs -> root_b:/copied_docs)
    let (status, copy_res) = send_request(
        &app,
        "POST",
        "/api/v1/files/transfer",
        Some(json!({
            "source_root_id": root_a.root_id,
            "source_path": "/docs",
            "dest_root_id": root_b.root_id,
            "dest_path": "/copied_docs",
            "mode": "copy"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(copy_res["status"], "copied");
    assert_eq!(copy_res["files_transferred"], 1);
    assert!(root_a_dir.join("docs").join("plan.md").exists());
    assert_eq!(
        fs::read(root_b_dir.join("copied_docs").join("plan.md")).unwrap(),
        b"# Roadmap\n- Step 1"
    );

    // 2. Inline download supports `?inline=true` without attachment header
    let (dl_status, dl_headers, dl_body) = send_raw_request(
        &app,
        "GET",
        &format!(
            "/api/v1/files/download?root_id={}&path=/copied_docs/plan.md&inline=true",
            root_b.root_id
        ),
        Vec::new(),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(dl_status, StatusCode::OK);
    assert!(dl_headers
        .get(header::CONTENT_DISPOSITION)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("inline;"));
    assert_eq!(dl_body.as_ref(), b"# Roadmap\n- Step 1");

    // 3. Cross-root MOVE removes source file after verified destination write
    let (status, move_res) = send_request(
        &app,
        "POST",
        "/api/v1/files/transfer",
        Some(json!({
            "source_root_id": root_a.root_id,
            "source_path": "/notes.txt",
            "dest_root_id": root_b.root_id,
            "dest_path": "/moved_notes.txt",
            "mode": "move"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(move_res["status"], "moved");
    assert!(!root_a_dir.join("notes.txt").exists());
    assert_eq!(
        fs::read(root_b_dir.join("moved_notes.txt")).unwrap(),
        b"Cross root copy/move payload"
    );

    // 4. Sandbox traversal protection: neither source nor dest can escape via `..`
    for bad_req in [
        json!({
            "source_root_id": root_a.root_id,
            "source_path": "/../secret.txt",
            "dest_root_id": root_b.root_id,
            "dest_path": "/safe.txt",
            "mode": "copy"
        }),
        json!({
            "source_root_id": root_b.root_id,
            "source_path": "/moved_notes.txt",
            "dest_root_id": root_a.root_id,
            "dest_path": "/sub/../../escaped.txt",
            "mode": "copy"
        }),
    ] {
        let (st, _) = send_request(
            &app,
            "POST",
            "/api/v1/files/transfer",
            Some(bad_req),
            Some(&admin_token),
        )
        .await;
        assert_ne!(st, StatusCode::OK, "Traversal path must be rejected");
    }

    // 5. ReadOnly violations: cannot move out of ReadOnly root or copy into ReadOnly root
    let (st_into_ro, err_ro) = send_request(
        &app,
        "POST",
        "/api/v1/files/transfer",
        Some(json!({
            "source_root_id": root_b.root_id,
            "source_path": "/moved_notes.txt",
            "dest_root_id": root_ro.root_id,
            "dest_path": "/blocked.txt",
            "mode": "copy"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(st_into_ro, StatusCode::FORBIDDEN);
    assert_eq!(err_ro["error"]["code"], "READ_ONLY_VIOLATION");

    let (st_move_from_ro, err_move_ro) = send_request(
        &app,
        "POST",
        "/api/v1/files/transfer",
        Some(json!({
            "source_root_id": root_ro.root_id,
            "source_path": "/locked.pdf",
            "dest_root_id": root_b.root_id,
            "dest_path": "/locked.pdf",
            "mode": "move"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(st_move_from_ro, StatusCode::FORBIDDEN);
    assert_eq!(err_move_ro["error"]["code"], "READ_ONLY_VIOLATION");

    // Copying FROM ReadOnly root TO ReadWrite root succeeds
    let (st_copy_from_ro, _) = send_request(
        &app,
        "POST",
        "/api/v1/files/transfer",
        Some(json!({
            "source_root_id": root_ro.root_id,
            "source_path": "/locked.pdf",
            "dest_root_id": root_b.root_id,
            "dest_path": "/locked_copy.pdf",
            "mode": "copy"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(st_copy_from_ro, StatusCode::OK);

    // 6. Guest Forbidden + ACL ReadOnly enforcement on destination root
    let (st_guest, _) = send_request(
        &app,
        "POST",
        "/api/v1/files/transfer",
        Some(json!({
            "source_root_id": root_ro.root_id,
            "source_path": "/locked.pdf",
            "dest_root_id": root_b.root_id,
            "dest_path": "/guest.pdf",
            "mode": "copy"
        })),
        Some(&guest_token),
    )
    .await;
    assert_eq!(st_guest, StatusCode::FORBIDDEN);

    state.root_acls.upsert_grant(
        &root_b.root_id,
        umh_api::middleware::acl::AclPrincipalType::Account,
        &alice_acc.id,
        umh_api::middleware::acl::AclPermission::ReadOnly,
    );
    let (st_alice, _) = send_request(
        &app,
        "POST",
        "/api/v1/files/transfer",
        Some(json!({
            "source_root_id": root_ro.root_id,
            "source_path": "/locked.pdf",
            "dest_root_id": root_b.root_id,
            "dest_path": "/alice_blocked.pdf",
            "mode": "copy"
        })),
        Some(&alice_token),
    )
    .await;
    assert_eq!(st_alice, StatusCode::FORBIDDEN);

    let _ = fs::remove_dir_all(&root_a_dir);
    let _ = fs::remove_dir_all(&root_b_dir);
    let _ = fs::remove_dir_all(&root_ro_dir);
}
