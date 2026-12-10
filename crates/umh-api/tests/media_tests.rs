//! Integration test suite for Media Library REST API endpoints (`FR-MED-001`..`008`, `FR-IAM-008`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_identity::AccountRole;
use umh_media::{
    models::{CastMember, Episode, Movie, Season, Series},
    taxonomy::{ContentRating, Genre, SeriesStatus},
};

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

fn create_auth_token(state: &AppState, username: &str, role: AccountRole) -> String {
    let acc = state
        .account_manager
        .create_account(username, "SuperSecurePass123!", role)
        .expect("account created");

    let pair = state
        .session_token_manager
        .create_session(&acc.id, None, "dev_media_client", role)
        .expect("session created");

    pair.access_token
}

fn sample_movie(id: &str, title: &str, year: i32, genre: Genre) -> Movie {
    Movie {
        id: id.to_string(),
        file_id: format!("f_{id}"),
        title: title.to_string(),
        sort_title: title.to_string(),
        original_title: None,
        release_year: Some(year),
        duration_secs: 7200,
        overview: Some(format!("Overview of {title}")),
        tagline: None,
        content_rating: ContentRating::PG13,
        genres: vec![genre],
        studio: Some("Universal".to_string()),
        directors: vec!["Director X".to_string()],
        writers: vec![],
        cast: vec![CastMember {
            name: "Actor A".to_string(),
            character: "Hero".to_string(),
            order: 0,
            photo_path: None,
        }],
        poster_path: None,
        backdrop_path: None,
        community_rating: Some(8.5),
        versions: vec![],
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

fn sample_series_with_episodes(series_id: &str, title: &str) -> Series {
    let ep1 = Episode {
        id: format!("{series_id}_s01e01"),
        series_id: series_id.to_string(),
        season_number: 1,
        episode_number: 1,
        absolute_number: None,
        title: "Pilot".to_string(),
        overview: Some("First episode".to_string()),
        air_date: Some("2026-01-01".to_string()),
        duration_secs: 3000,
        thumbnail_path: None,
        community_rating: Some(9.0),
        versions: vec![],
    };

    let ep2 = Episode {
        id: format!("{series_id}_s01e02"),
        series_id: series_id.to_string(),
        season_number: 1,
        episode_number: 2,
        absolute_number: None,
        title: "The Cat's in the Bag...".to_string(),
        overview: Some("Second episode".to_string()),
        air_date: Some("2026-01-08".to_string()),
        duration_secs: 2900,
        thumbnail_path: None,
        community_rating: Some(9.1),
        versions: vec![],
    };

    let season = Season {
        id: format!("{series_id}_s01"),
        series_id: series_id.to_string(),
        season_number: 1,
        title: Some("Season 1".to_string()),
        overview: None,
        poster_path: None,
        episodes: vec![ep1, ep2],
    };

    Series {
        id: series_id.to_string(),
        title: title.to_string(),
        sort_title: title.to_string(),
        original_title: None,
        first_aired_year: Some(2026),
        overview: Some(format!("Overview of {title}")),
        status: SeriesStatus::Continuing,
        content_rating: ContentRating::TVMA,
        genres: vec![Genre::Drama, Genre::Crime],
        network: Some("AMC".to_string()),
        poster_path: None,
        backdrop_path: None,
        community_rating: Some(9.5),
        seasons: vec![season],
    }
}

#[tokio::test]
async fn test_movies_query_filter_and_details() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "alice_media", AccountRole::StandardUser);

    // Seed movies
    {
        let mut catalog = state.media_catalog.write().unwrap();
        catalog.insert_movie(sample_movie("mov_matrix", "The Matrix", 1999, Genre::SciFi));
        catalog.insert_movie(sample_movie(
            "mov_inception",
            "Inception",
            2010,
            Genre::Action,
        ));
    }

    let app = build_router(state);

    // 1. List all movies
    let (status, list) =
        send_request(&app, "GET", "/api/v1/media/movies", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    let arr = list.as_array().unwrap();
    assert_eq!(arr.len(), 2);

    // 2. Query filter by substring search
    let (status, search_list) = send_request(
        &app,
        "GET",
        "/api/v1/media/movies?q=matrix",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let search_arr = search_list.as_array().unwrap();
    assert_eq!(search_arr.len(), 1);
    assert_eq!(search_arr[0]["title"], "The Matrix");

    // 3. Get single movie by ID
    let (status, movie) = send_request(
        &app,
        "GET",
        "/api/v1/media/movies/mov_matrix",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(movie["title"], "The Matrix");
    assert_eq!(movie["release_year"], 1999);

    // 4. Get nonexistent movie -> 404
    let (status, _) = send_request(
        &app,
        "GET",
        "/api/v1/media/movies/mov_nonexistent",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_series_and_unified_cross_domain_search() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "bob_media", AccountRole::StandardUser);

    {
        let mut catalog = state.media_catalog.write().unwrap();
        catalog.insert_movie(sample_movie(
            "mov_dark_knight",
            "The Dark Knight",
            2008,
            Genre::Action,
        ));
        catalog.insert_series(sample_series_with_episodes("series_bb", "Breaking Bad"));
    }

    let app = build_router(state);

    // 1. List series
    let (status, series_list) =
        send_request(&app, "GET", "/api/v1/media/series", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    let s_arr = series_list.as_array().unwrap();
    assert_eq!(s_arr.len(), 1);
    assert_eq!(s_arr[0]["title"], "Breaking Bad");

    // 2. Get series with episodes
    let (status, series) = send_request(
        &app,
        "GET",
        "/api/v1/media/series/series_bb",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        series["seasons"][0]["episodes"].as_array().unwrap().len(),
        2
    );

    // 3. Unified search (`FR-MED-004`)
    let (status, search_res) = send_request(
        &app,
        "GET",
        "/api/v1/media/search?q=knight",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(search_res["movies"].as_array().unwrap().len(), 1);
    assert_eq!(search_res["movies"][0]["title"], "The Dark Knight");
    assert_eq!(search_res["series"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_media_scanner_trigger_and_status() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "admin_scanner", AccountRole::SuperAdmin);
    let user_token = create_auth_token(&state, "user_scanner", AccountRole::StandardUser);

    let app = build_router(state);

    // 1. Non-admin triggers scan -> 403 Forbidden
    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({ "force_rescan": true })),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 2. Admin triggers scan -> 202 Accepted
    let (status, scan_res) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({ "force_rescan": true })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(scan_res["status"], "scan_initiated");

    // 3. Query scanner progress telemetry (`FR-MED-001`, `FR-MED-005`)
    let (status, status_res) = send_request(
        &app,
        "GET",
        "/api/v1/media/scan/status",
        None,
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(status_res["phase"], "Completed");
}

#[tokio::test]
async fn test_watch_history_progress_and_threshold_state_machine() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "charlie_progress", AccountRole::StandardUser);
    let app = build_router(state);

    // 1. Playback under 3% / 30s threshold (10s of 1000s = 1%) -> Unplayed
    let (status, p1) = send_request(
        &app,
        "POST",
        "/api/v1/media/watch-history/progress",
        Some(serde_json::json!({
            "media_id": "item_100",
            "position_secs": 10,
            "duration_secs": 1000,
            "selected_audio_stream": 0,
            "selected_subtitle_stream": null,
            "subtitle_enabled": false
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(p1["state"], "Unplayed");

    // 2. Playback between 3% and 92% (500s of 1000s = 50%) -> InProgress
    let (status, p2) = send_request(
        &app,
        "POST",
        "/api/v1/media/watch-history/progress",
        Some(serde_json::json!({
            "media_id": "item_100",
            "position_secs": 500,
            "duration_secs": 1000,
            "selected_audio_stream": 0,
            "selected_subtitle_stream": 1,
            "subtitle_enabled": true
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(p2["state"], "InProgress");
    assert_eq!(p2["subtitle_enabled"], true);

    // 3. Playback past 92% threshold (950s of 1000s = 95%) -> Completed (`FR-MED-007`)
    let (status, p3) = send_request(
        &app,
        "POST",
        "/api/v1/media/watch-history/progress",
        Some(serde_json::json!({
            "media_id": "item_100",
            "position_secs": 950,
            "duration_secs": 1000
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(p3["state"], "Completed");
    assert_eq!(p3["play_count"], 1);

    // 4. Query recorded progress
    let (status, fetched_p) = send_request(
        &app,
        "GET",
        "/api/v1/media/watch-history/progress/item_100",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched_p["state"], "Completed");
}

#[tokio::test]
async fn test_continue_watching_and_next_up_recommendations() {
    let state = AppState::test_state();
    let token = create_auth_token(&state, "dan_nextup", AccountRole::StandardUser);

    {
        let mut catalog = state.media_catalog.write().unwrap();
        catalog.insert_movie(sample_movie(
            "mov_action",
            "Action Hero",
            2024,
            Genre::Action,
        ));
        catalog.insert_series(sample_series_with_episodes("series_epic", "Epic Drama"));
    }

    let app = build_router(state);

    // 1. Watch movie partially (50%) -> appears in Continue Watching
    let _ = send_request(
        &app,
        "POST",
        "/api/v1/media/watch-history/progress",
        Some(serde_json::json!({
            "media_id": "mov_action",
            "position_secs": 3600,
            "duration_secs": 7200
        })),
        Some(&token),
    )
    .await;

    let (status, cw_list) = send_request(
        &app,
        "GET",
        "/api/v1/media/continue-watching",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cw_arr = cw_list.as_array().unwrap();
    assert_eq!(cw_arr.len(), 1);
    assert_eq!(cw_arr[0]["media_id"], "mov_action");

    // 2. Mark episode S01E01 as completed -> Next Up computes S01E02 (`FR-MED-008`)!
    let (status, completed_res) = send_request(
        &app,
        "POST",
        "/api/v1/media/watch-history/completed",
        Some(serde_json::json!({
            "media_id": "series_epic_s01e01",
            "duration_secs": 3000
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(completed_res["state"], "Completed");

    let (status, next_up_list) =
        send_request(&app, "GET", "/api/v1/media/next-up", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    let next_up_arr = next_up_list.as_array().unwrap();
    assert_eq!(next_up_arr.len(), 1);
    assert_eq!(next_up_arr[0]["series_id"], "series_epic");
    assert_eq!(next_up_arr[0]["episode"]["episode_number"], 2);
    assert_eq!(
        next_up_arr[0]["episode"]["title"],
        "The Cat's in the Bag..."
    );

    // 3. Mark movie as unplayed -> removed from Continue Watching
    let (status, unplayed_res) = send_request(
        &app,
        "DELETE",
        "/api/v1/media/watch-history/unplayed/mov_action",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unplayed_res["reset"], true);

    let (_, cw_after) = send_request(
        &app,
        "GET",
        "/api/v1/media/continue-watching",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(cw_after.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_watch_history_list_and_photo_file_endpoint() {
    use umh_media::models::Photo;

    let state = AppState::test_state();
    let token = create_auth_token(&state, "photo_user", AccountRole::StandardUser);

    let temp_dir = std::env::temp_dir().join("umh_photo_preview_test");
    let _ = std::fs::create_dir_all(&temp_dir);
    let img_path = temp_dir.join("sample_preview.png");
    let png_bytes: Vec<u8> = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    std::fs::write(&img_path, &png_bytes).unwrap();

    {
        let mut catalog = state.media_catalog.write().unwrap();
        catalog.insert_photo(Photo {
            id: "photo_sample_1".into(),
            file_id: img_path.to_string_lossy().to_string(),
            title: "Sample Preview".into(),
            date_taken: None,
            width: 800,
            height: 600,
            orientation: None,
            camera_make: None,
            camera_model: None,
            lens_model: None,
            iso: None,
            exposure_time_sec: None,
            f_number: None,
            focal_length_mm: None,
            has_gps: false,
            gps_latitude: None,
            gps_longitude: None,
            gps_altitude_m: None,
            thumbnail_path: None,
        });
    }

    let app = build_router(state);

    // 1. Mark item completed -> returned in GET /api/v1/media/watch-history
    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/media/watch-history/completed",
        Some(serde_json::json!({
            "media_id": "mov_done_1",
            "duration_secs": 3600
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, history) = send_request(
        &app,
        "GET",
        "/api/v1/media/watch-history",
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let hist_arr = history.as_array().unwrap();
    assert_eq!(hist_arr.len(), 1);
    assert_eq!(hist_arr[0]["media_id"], "mov_done_1");
    assert_eq!(hist_arr[0]["state"], "Completed");

    // 2. Serve photo bytes cleanly with inferred image/png MIME type
    let req = axum::http::Request::builder()
        .method("GET")
        .uri(format!(
            "/api/v1/media/photos/photo_sample_1/file?token={token}"
        ))
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(app, req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get(axum::http::header::CONTENT_TYPE)
            .unwrap(),
        "image/png"
    );
    let body_bytes = axum::body::to_bytes(resp.into_body(), 1024).await.unwrap();
    assert_eq!(body_bytes.as_ref(), png_bytes.as_slice());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_incremental_scan_skips_unchanged_files() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "incr_admin", AccountRole::SuperAdmin);

    let temp_dir = std::env::temp_dir().join("umh_incremental_scan_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let _ = std::fs::create_dir_all(&temp_dir);
    std::fs::write(temp_dir.join("poster_sample.png"), b"fake_png_data").unwrap();

    let app = build_router(state);
    let scan_path = temp_dir.to_string_lossy().to_string();

    // First incremental pass discovers & indexes the file (0 skipped)
    let (status, first_res) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({ "path": scan_path, "force_rescan": false })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(first_res["items_discovered"], 1);
    assert_eq!(first_res["items_probed"], 1);
    assert_eq!(first_res["items_skipped"], 0);

    // Second incremental pass skips unchanged mtime cleanly
    let (status, second_res) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({ "path": temp_dir.to_string_lossy(), "force_rescan": false })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(second_res["items_discovered"], 1);
    assert_eq!(second_res["items_probed"], 0);
    assert_eq!(second_res["items_skipped"], 1);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_scanned_movies_store_physical_file_path_for_playback() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "movie_scan_admin", AccountRole::SuperAdmin);

    let temp_dir = std::env::temp_dir().join("umh_movie_file_path_scan_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let _ = std::fs::create_dir_all(&temp_dir);
    let mp4_path = temp_dir.join("Big Buck Bunny (2008).mp4");
    let mov_path = temp_dir.join("Clip Sample (2026).mov");
    let gen_clip = |dest: &std::path::Path| -> bool {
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
    if !gen_clip(&mp4_path) {
        std::fs::write(&mp4_path, b"fake_mp4_header").unwrap();
    }
    if !gen_clip(&mov_path) {
        std::fs::write(&mov_path, b"fake_mov_header").unwrap();
    }

    let app = build_router(state);
    let (status, scan_res) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({ "path": temp_dir.to_string_lossy(), "force_rescan": true })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(scan_res["items_discovered"], 2);

    let (status, movies) = send_request(
        &app,
        "GET",
        "/api/v1/media/movies",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let arr = movies.as_array().unwrap();
    assert_eq!(arr.len(), 2);

    for movie in arr {
        let fid = movie["file_id"].as_str().unwrap();
        let ver_fid = movie["versions"][0]["file_id"].as_str().unwrap();
        assert_eq!(fid, ver_fid);
        assert!(
            std::path::Path::new(ver_fid).is_file(),
            "Expected movie version file_id to be a real OS path, got '{ver_fid}'"
        );
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_catalog_watch_history_favorites_and_audit_persist_across_restarts() {
    use umh_crypto::identity::DeviceIdentityKeypair;
    use umh_storage::db::SqliteDb;

    let temp_dir = std::env::temp_dir().join("umh_subphase_1_1_2_persistence_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let media_dir = temp_dir.join("media");
    let _ = std::fs::create_dir_all(&media_dir);
    let db_path = temp_dir.join("umh.db");

    let mp4_path = media_dir.join("Solaris (1972).mp4");
    let ep_path = media_dir.join("Cosmos.S01E01.mp4");
    let png_path = media_dir.join("Nebula.png");
    let gen_clip = |dest: &std::path::Path| -> bool {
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
    if !gen_clip(&mp4_path) {
        std::fs::write(&mp4_path, b"fake_mp4").unwrap();
    }
    if !gen_clip(&ep_path) {
        std::fs::write(&ep_path, b"fake_ep").unwrap();
    }
    std::fs::write(&png_path, [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();

    let signing_key = [0x51u8; 32];
    let host_seed = [0x15u8; 32];
    let movie_id: String;

    // Boot #1: Scan media, save watch history, favorite item, and record audited admin change
    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state = AppState::new(
            umh_api::ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&host_seed),
            Some(db),
        )
        .with_session_signing_key(signing_key)
        .with_artwork_dir(temp_dir.join("artwork"));
        let _ = state.hydrate_identity_from_db().await.unwrap();
        let _ = state
            .hydrate_catalog_history_and_audit_from_db()
            .await
            .unwrap();
        let app = build_router(state.clone());

        let boot_tok = state.bootstrap_manager.get_token().unwrap();
        let (st, _) = send_request(
            &app,
            "POST",
            "/api/v1/auth/bootstrap",
            Some(serde_json::json!({
                "token": boot_tok,
                "username": "cat_admin",
                "password": "CatPassword123!"
            })),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);

        let (st, login) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(serde_json::json!({
                "username": "cat_admin",
                "password": "CatPassword123!"
            })),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let tok = login["access_token"].as_str().unwrap();

        let (st, scan_res) = send_request(
            &app,
            "POST",
            "/api/v1/media/scan",
            Some(serde_json::json!({
                "path": media_dir.to_string_lossy(),
                "force_rescan": true
            })),
            Some(tok),
        )
        .await;
        assert_eq!(st, StatusCode::ACCEPTED);
        assert_eq!(scan_res["items_discovered"], 3);

        let (st, movies) = send_request(&app, "GET", "/api/v1/media/movies", None, Some(tok)).await;
        assert_eq!(st, StatusCode::OK);
        movie_id = movies[0]["id"].as_str().unwrap().to_string();

        let (st, _) = send_request(
            &app,
            "POST",
            "/api/v1/media/watch-history/progress",
            Some(serde_json::json!({
                "media_id": movie_id,
                "position_secs": 300,
                "duration_secs": 600
            })),
            Some(tok),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        let (st, _) = send_request(
            &app,
            "POST",
            &format!("/api/v1/media/favorites/{movie_id}"),
            None,
            Some(tok),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        let (st, _) =
            send_request(&app, "POST", "/api/v1/admin/audit/export", None, Some(tok)).await;
        assert_eq!(st, StatusCode::OK);
    }

    // Boot #2: Fresh host restores identity, catalog, mtimes, history, favorites & continuous audit chain
    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state = AppState::new(
            umh_api::ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&host_seed),
            Some(db),
        )
        .with_session_signing_key(signing_key)
        .with_artwork_dir(temp_dir.join("artwork"));
        let _ = state.hydrate_identity_from_db().await.unwrap();
        let _ = state
            .hydrate_catalog_history_and_audit_from_db()
            .await
            .unwrap();
        let app = build_router(state.clone());

        let (st, login) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(serde_json::json!({
                "username": "cat_admin",
                "password": "CatPassword123!"
            })),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let tok = login["access_token"].as_str().unwrap();

        let (st, movies) = send_request(&app, "GET", "/api/v1/media/movies", None, Some(tok)).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(movies.as_array().unwrap().len(), 1);
        assert_eq!(movies[0]["id"], movie_id);

        let (st, series) = send_request(&app, "GET", "/api/v1/media/series", None, Some(tok)).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(series.as_array().unwrap().len(), 1);

        let (st, photos) = send_request(&app, "GET", "/api/v1/media/photos", None, Some(tok)).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(photos.as_array().unwrap().len(), 1);

        let (st, prog) = send_request(
            &app,
            "GET",
            &format!("/api/v1/media/watch-history/progress/{movie_id}"),
            None,
            Some(tok),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(prog["position_secs"], 300);
        assert_eq!(prog["state"], "InProgress");

        let (st, favs) =
            send_request(&app, "GET", "/api/v1/media/favorites", None, Some(tok)).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(favs.as_array().unwrap().len(), 1);
        assert_eq!(favs[0]["media_id"], movie_id);

        let (st, scan2) = send_request(
            &app,
            "POST",
            "/api/v1/media/scan",
            Some(serde_json::json!({
                "path": media_dir.to_string_lossy(),
                "force_rescan": false
            })),
            Some(tok),
        )
        .await;
        assert_eq!(st, StatusCode::ACCEPTED);
        assert_eq!(scan2["items_discovered"], 3);
        assert_eq!(scan2["items_probed"], 0);
        assert_eq!(scan2["items_skipped"], 3);

        let (st, _) =
            send_request(&app, "POST", "/api/v1/admin/audit/export", None, Some(tok)).await;
        assert_eq!(st, StatusCode::OK);

        let (st, verify) =
            send_request(&app, "POST", "/api/v1/admin/audit/verify", None, Some(tok)).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(verify["is_valid"], true);
        assert_eq!(verify["total_records_verified"], 2);
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}

static TMDB_ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn test_subphase_3_2_1_fts5_search_filters_tags_and_acl_isolation() {
    use umh_media::{
        models::MediaVersion,
        taxonomy::{HdrFormat, ResolutionLabel},
    };
    use umh_storage::{db::SqliteDb, manager::EnrollRootRequest, StorageAccessMode, StorageClass};

    let temp_dir = std::env::temp_dir().join("umh_subphase_3_2_1_search_tags_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let _ = std::fs::create_dir_all(&temp_dir);
    let db_path = temp_dir.join("umh.db");

    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let state = AppState::new(
        umh_api::ApiServerConfig::test_config(),
        umh_crypto::identity::DeviceIdentityKeypair::generate(),
        Some(db),
    )
    .with_artwork_dir(temp_dir.join("artwork"));

    let app = build_router(state.clone());
    let admin_tok = create_auth_token(&state, "search_admin", AccountRole::SuperAdmin);
    let viewer_acc = state
        .account_manager
        .create_account(
            "search_viewer",
            "SuperSecurePass123!",
            AccountRole::StandardUser,
        )
        .unwrap();
    let viewer_tok = state
        .session_token_manager
        .create_session(
            &viewer_acc.id,
            None,
            "dev_viewer",
            AccountRole::StandardUser,
        )
        .unwrap()
        .access_token;

    let public_root = temp_dir.join("public");
    let secret_root = temp_dir.join("secret");
    let _ = std::fs::create_dir_all(&public_root);
    let _ = std::fs::create_dir_all(&secret_root);

    let r_pub = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Public".into(),
                path: public_root.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "test_host",
        )
        .await
        .unwrap();
    let _r_sec = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Secret".into(),
                path: secret_root.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "test_host",
        )
        .await
        .unwrap();

    // Enforce root ACLs so viewer can ONLY see public_root
    let (st, _) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/storage/roots/{}/acl", r_pub.root_id),
        Some(serde_json::json!({
            "principal_type": "account",
            "principal_id": viewer_acc.id,
            "permission": "read_only"
        })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let mut m1 = sample_movie("mov_hyperion", "Hyperion Rising", 2024, Genre::SciFi);
    m1.file_id = public_root
        .join("Hyperion Rising (2024).mkv")
        .to_string_lossy()
        .to_string();
    m1.overview = Some("A deep-space anomaly thriller in 4K HDR.".to_string());
    m1.cast = vec![CastMember {
        name: "Elena Vance".to_string(),
        character: "Cmdr. Vance".to_string(),
        order: 0,
        photo_path: None,
    }];
    m1.versions = vec![MediaVersion {
        version_id: "ver_hyp".to_string(),
        file_id: m1.file_id.clone(),
        host_id: "local".to_string(),
        resolution: ResolutionLabel::Res2160p_4K,
        width: 3840,
        height: 2160,
        video_codec: "hevc".to_string(),
        bitrate_kbps: 15000,
        hdr: HdrFormat::Hdr10,
        frame_rate: 23.976,
        audio_streams: vec![],
        subtitle_streams: vec![],
        edition: None,
    }];

    let mut m2 = sample_movie("mov_secret", "Classified Vault Horizon", 2021, Genre::Drama);
    m2.file_id = secret_root
        .join("Classified.mp4")
        .to_string_lossy()
        .to_string();
    m2.versions = vec![MediaVersion {
        version_id: "ver_sec".to_string(),
        file_id: m2.file_id.clone(),
        host_id: "local".to_string(),
        resolution: ResolutionLabel::Res1080p,
        width: 1920,
        height: 1080,
        video_codec: "h264".to_string(),
        bitrate_kbps: 5000,
        hdr: HdrFormat::Sdr,
        frame_rate: 24.0,
        audio_streams: vec![],
        subtitle_streams: vec![],
        edition: None,
    }];

    {
        let mut cat = state.media_catalog.write().unwrap();
        cat.insert_movie(m1);
        cat.insert_movie(m2);
    }
    state.sync_catalog_to_fts5().await;

    let (st, res) = send_request(
        &app,
        "GET",
        "/api/v1/search?q=Hyperion&domain=movies&genre=Sci-Fi&year=2024&resolution=4K&codec=hevc",
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(res["engine"], "sqlite_fts5");
    assert_eq!(res["movies"].as_array().unwrap().len(), 1);
    assert_eq!(res["movies"][0]["id"], "mov_hyperion");
    assert!(res["elapsed_ms"].as_f64().unwrap() < 100.0);
    assert!(res["facets"]["genres"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "Sci-Fi"));
    assert!(res["facets"]["resolutions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "4K"));
    assert!(res["facets"]["codecs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "hevc"));

    let (st, res_miss) = send_request(
        &app,
        "GET",
        "/api/v1/search?q=Hyperion&codec=av1",
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(res_miss["movies"].as_array().unwrap().len(), 0);

    let (st, viewer_search) = send_request(
        &app,
        "GET",
        "/api/v1/search?q=Classified",
        None,
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(viewer_search["movies"].as_array().unwrap().len(), 0);

    let (st, tagged) = send_request(
        &app,
        "POST",
        "/api/v1/media/items/mov_hyperion/tags",
        Some(serde_json::json!({ "tag": "Cyberpunk" })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tagged["tags"], serde_json::json!(["cyberpunk"]));

    let (st, v_tagged) = send_request(
        &app,
        "POST",
        "/api/v1/media/items/mov_hyperion/tags",
        Some(serde_json::json!({ "tag": "WeekendWatch" })),
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v_tagged["tags"], serde_json::json!(["weekendwatch"]));

    let (st, admin_tags) =
        send_request(&app, "GET", "/api/v1/media/tags", None, Some(&admin_tok)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(admin_tags["tags"].as_array().unwrap().len(), 1);
    assert_eq!(admin_tags["tags"][0]["tag"], "cyberpunk");

    let (st, tag_search) = send_request(
        &app,
        "GET",
        "/api/v1/search?tag=cyberpunk",
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tag_search["movies"].as_array().unwrap().len(), 1);
    assert_eq!(tag_search["movies"][0]["id"], "mov_hyperion");

    let (st, untagged) = send_request(
        &app,
        "DELETE",
        "/api/v1/media/items/mov_hyperion/tags/cyberpunk",
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(untagged["tags"].as_array().unwrap().len(), 0);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_subphase_3_2_1_offline_nfo_sidecar_artwork_and_opt_in_tmdb_mock() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use umh_storage::db::SqliteDb;

    let _env_guard = TMDB_ENV_LOCK.lock().await;
    std::env::remove_var("UMH_TMDB_API_KEY");
    std::env::remove_var("UMH_TMDB_BASE_URL");
    std::env::remove_var("UMH_TMDB_IMAGE_BASE_URL");

    let temp_dir = std::env::temp_dir().join("umh_subphase_3_2_1_nfo_tmdb_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let media_dir = temp_dir.join("library");
    let show_dir = media_dir.join("Nebula Station");
    let season_dir = show_dir.join("Season 1");
    let artwork_dir = temp_dir.join("artwork");
    std::fs::create_dir_all(&season_dir).unwrap();
    std::fs::create_dir_all(&artwork_dir).unwrap();

    let mut fake_jpg: Vec<u8> = vec![
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x00, 0x01,
    ];
    fake_jpg.extend_from_slice(&[0x42u8; 128]);
    fake_jpg.extend_from_slice(&[0xFF, 0xD9]);

    let gen_clip = |dest: &std::path::Path| -> bool {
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

    let stardust_dir = media_dir.join("Stardust Echoes (2022)");
    let quantum_dir = media_dir.join("Quantum Drift (2020)");
    std::fs::create_dir_all(&stardust_dir).unwrap();
    std::fs::create_dir_all(&quantum_dir).unwrap();

    let movie_mp4 = stardust_dir.join("Stardust Echoes (2022).mp4");
    assert!(
        gen_clip(&movie_mp4),
        "ffmpeg must generate sample test clip"
    );
    std::fs::write(
        stardust_dir.join("Stardust Echoes (2022).nfo"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<movie>
  <title>Stardust Echoes</title>
  <year>2022</year>
  <plot>Offline local NFO plot description verified without network calls.</plot>
  <rating>8.4</rating>
  <genre>Sci-Fi</genre>
  <genre>Adventure</genre>
  <studio>Orbital Pictures</studio>
</movie>"#,
    )
    .unwrap();
    std::fs::write(
        stardust_dir.join("Stardust Echoes (2022)-poster.jpg"),
        &fake_jpg,
    )
    .unwrap();
    std::fs::write(
        stardust_dir.join("Stardust Echoes (2022)-fanart.jpg"),
        &fake_jpg,
    )
    .unwrap();

    let bare_mp4 = quantum_dir.join("Quantum Drift (2020).mp4");
    assert!(gen_clip(&bare_mp4), "ffmpeg must generate sample bare clip");

    std::fs::write(
        show_dir.join("tvshow.nfo"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<tvshow>
  <title>Nebula Station</title>
  <year>2021</year>
  <plot>Deep-space relay crew story from local tvshow.nfo.</plot>
  <rating>9.1</rating>
  <studio>Nova Network</studio>
  <genre>Drama</genre>
</tvshow>"#,
    )
    .unwrap();
    std::fs::write(show_dir.join("poster.jpg"), &fake_jpg).unwrap();
    std::fs::write(show_dir.join("fanart.jpg"), &fake_jpg).unwrap();
    let ep_mp4 = season_dir.join("Nebula.Station.S01E01.mp4");
    assert!(gen_clip(&ep_mp4), "ffmpeg must generate sample ep clip");

    let db = SqliteDb::open_and_migrate(&temp_dir.join("umh.db"))
        .await
        .unwrap();
    let state = AppState::new(
        umh_api::ApiServerConfig::test_config(),
        umh_crypto::identity::DeviceIdentityKeypair::generate(),
        Some(db),
    )
    .with_artwork_dir(&artwork_dir);

    let app = build_router(state.clone());
    let admin_tok = create_auth_token(&state, "nfo_admin", AccountRole::SuperAdmin);

    let (st, scan_res) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({
            "path": media_dir.to_string_lossy(),
            "force_rescan": true
        })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    assert!(scan_res["items_discovered"].as_u64().unwrap() >= 3);

    let (st, movies) =
        send_request(&app, "GET", "/api/v1/media/movies", None, Some(&admin_tok)).await;
    assert_eq!(st, StatusCode::OK);
    let m_arr = movies.as_array().unwrap();
    let stardust = m_arr
        .iter()
        .find(|m| m["title"] == "Stardust Echoes")
        .unwrap();
    let stardust_id = stardust["id"].as_str().unwrap();
    assert_eq!(
        stardust["overview"].as_str().unwrap(),
        "Offline local NFO plot description verified without network calls."
    );
    assert_eq!(stardust["studio"], "Orbital Pictures");

    let quantum = m_arr
        .iter()
        .find(|m| m["title"].as_str().is_some_and(|t| t.contains("Quantum")))
        .unwrap_or_else(|| panic!("Quantum Drift missing from scanned movies: {m_arr:?}"));
    let quantum_id = quantum["id"].as_str().unwrap().to_string();

    for kind in ["poster", "backdrop"] {
        let req = Request::builder()
            .method("GET")
            .uri(format!("/api/v1/media/items/{stardust_id}/artwork/{kind}"))
            .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(bytes.as_ref(), fake_jpg.as_slice());
    }

    let (st, series_list) =
        send_request(&app, "GET", "/api/v1/media/series", None, Some(&admin_tok)).await;
    assert_eq!(st, StatusCode::OK);
    let neb = &series_list.as_array().unwrap()[0];
    assert_eq!(neb["title"], "Nebula Station");
    assert_eq!(
        neb["overview"],
        "Deep-space relay crew story from local tvshow.nfo."
    );
    assert_eq!(neb["network"], "Nova Network");

    let (st, offline_enrich) = send_request(
        &app,
        "POST",
        &format!("/api/v1/media/items/{quantum_id}/enrich"),
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(offline_enrich["offline_only"], true);
    assert_eq!(offline_enrich["enriched"], false);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let jpg_for_srv = fake_jpg.clone();
    let srv_handle = tokio::spawn(async move {
        for _ in 0..4 {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let jpg = jpg_for_srv.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req_str = String::from_utf8_lossy(&buf[..n]);
                if req_str.contains("/search/movie") {
                    let body = serde_json::json!({
                        "results": [{
                            "id": 9001,
                            "overview": "Mocked TMDb overview fetched via opt-in API key.",
                            "vote_average": 8.8,
                            "release_date": "2020-07-15",
                            "poster_path": "/q-poster.jpg",
                            "backdrop_path": "/q-backdrop.jpg"
                        }]
                    })
                    .to_string();
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                } else {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        jpg.len()
                    );
                    let _ = sock.write_all(header.as_bytes()).await;
                    let _ = sock.write_all(&jpg).await;
                }
            });
        }
    });

    std::env::set_var("UMH_TMDB_API_KEY", "test_tmdb_key_321");
    std::env::set_var("UMH_TMDB_BASE_URL", format!("http://{addr}"));
    std::env::set_var("UMH_TMDB_IMAGE_BASE_URL", format!("http://{addr}/w780"));

    let (st, online_enrich) = send_request(
        &app,
        "POST",
        &format!("/api/v1/media/items/{quantum_id}/enrich"),
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(online_enrich["offline_only"], false);
    assert_eq!(online_enrich["enriched"], true);

    let (st, enriched_mov) = send_request(
        &app,
        "GET",
        &format!("/api/v1/media/movies/{quantum_id}"),
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        enriched_mov["overview"],
        "Mocked TMDb overview fetched via opt-in API key."
    );

    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/media/items/{quantum_id}/artwork/poster"))
        .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    std::env::remove_var("UMH_TMDB_API_KEY");
    std::env::remove_var("UMH_TMDB_BASE_URL");
    std::env::remove_var("UMH_TMDB_IMAGE_BASE_URL");
    srv_handle.abort();
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_subphase_3_2_2_collections_playlists_favorites_and_recommendations_profile_isolation()
{
    use umh_storage::db::SqliteDb;

    let temp_dir = std::env::temp_dir().join("umh_subphase_3_2_2_collections_playlists_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let _ = std::fs::create_dir_all(&temp_dir);
    let db = SqliteDb::open_and_migrate(&temp_dir.join("umh.db"))
        .await
        .unwrap();

    let state = AppState::new(
        umh_api::ApiServerConfig::test_config(),
        umh_crypto::identity::DeviceIdentityKeypair::generate(),
        Some(db),
    )
    .with_artwork_dir(temp_dir.join("artwork"));
    let app = build_router(state.clone());

    let alice_tok = create_auth_token(&state, "alice_322", AccountRole::StandardUser);
    let bob_tok = create_auth_token(&state, "bob_322", AccountRole::StandardUser);

    let mut m_scifi_1 = sample_movie("mov_blade", "Blade Runner 2049", 2017, Genre::SciFi);
    m_scifi_1.community_rating = Some(9.1);
    let mut m_scifi_2 = sample_movie("mov_dune", "Dune: Part Two", 2024, Genre::SciFi);
    m_scifi_2.community_rating = Some(8.9);
    let mut m_drama = sample_movie("mov_slow", "Quiet Harbor", 2020, Genre::Drama);
    m_drama.community_rating = Some(6.1);

    {
        let mut cat = state.media_catalog.write().unwrap();
        cat.insert_movie(m_scifi_1);
        cat.insert_movie(m_scifi_2);
        cat.insert_movie(m_drama);
    }

    // 1. Verify /api/v1/favorites alias + per-profile isolation
    let (st, fav) = send_request(
        &app,
        "POST",
        "/api/v1/favorites/mov_blade",
        None,
        Some(&alice_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(fav["is_favorite"], true);

    let (st, alice_favs) =
        send_request(&app, "GET", "/api/v1/favorites", None, Some(&alice_tok)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(alice_favs.as_array().unwrap().len(), 1);

    let (st, bob_favs) = send_request(&app, "GET", "/api/v1/favorites", None, Some(&bob_tok)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bob_favs.as_array().unwrap().len(), 0);

    // 2. Collections CRUD + Reorder + Profile Isolation
    let (st, col) = send_request(
        &app,
        "POST",
        "/api/v1/collections",
        Some(serde_json::json!({ "name": "Sci-Fi Vault", "description": "Neon futures" })),
        Some(&alice_tok),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let col_id = col["id"].as_str().unwrap().to_string();

    for mid in ["mov_blade", "mov_dune"] {
        let (st, _) = send_request(
            &app,
            "POST",
            &format!("/api/v1/collections/{col_id}/items"),
            Some(serde_json::json!({ "media_id": mid, "media_kind": "movie" })),
            Some(&alice_tok),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    let (st, reordered_col) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/collections/{col_id}/reorder"),
        Some(serde_json::json!({ "media_ids": ["mov_dune", "mov_blade"] })),
        Some(&alice_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(reordered_col["items"][0]["media_id"], "mov_dune");
    assert_eq!(reordered_col["items"][1]["media_id"], "mov_blade");

    let (st, bob_cols) =
        send_request(&app, "GET", "/api/v1/collections", None, Some(&bob_tok)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bob_cols["collections"].as_array().unwrap().len(), 0);

    // Bob cannot modify Alice's collection
    let (st, _) = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/collections/{col_id}"),
        None,
        Some(&bob_tok),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 3. Playlists CRUD + Reordering + Missing/Stale Cleanup + Profile Isolation
    let (st, pl) = send_request(
        &app,
        "POST",
        "/api/v1/playlists",
        Some(serde_json::json!({ "name": "Friday Queue", "media_domain": "video" })),
        Some(&alice_tok),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let pl_id = pl["id"].as_str().unwrap().to_string();

    for mid in ["mov_blade", "mov_missing_deleted_file", "mov_dune"] {
        let (st, _) = send_request(
            &app,
            "POST",
            &format!("/api/v1/playlists/{pl_id}/items"),
            Some(serde_json::json!({ "media_id": mid, "media_kind": "movie" })),
            Some(&alice_tok),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    let (st, pls) = send_request(&app, "GET", "/api/v1/playlists", None, Some(&alice_tok)).await;
    assert_eq!(st, StatusCode::OK);
    let pl_items = pls["playlists"][0]["items"].as_array().unwrap();
    assert_eq!(pl_items.len(), 3);
    assert_eq!(pls["playlists"][0]["stale_count"], 1);
    assert_eq!(pl_items[1]["available"], false);

    // Reorder Dune ahead of Blade Runner using item_id
    let item0 = pl_items[0]["item_id"].as_str().unwrap().to_string();
    let item1 = pl_items[1]["item_id"].as_str().unwrap().to_string();
    let item2 = pl_items[2]["item_id"].as_str().unwrap().to_string();
    let (st, pl_reordered) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/playlists/{pl_id}/reorder"),
        Some(serde_json::json!({ "item_ids": [item2, item0, item1] })),
        Some(&alice_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pl_reordered["items"][0]["media_id"], "mov_dune");
    assert_eq!(pl_reordered["items"][1]["media_id"], "mov_blade");

    // Clean up stale missing entry
    let (st, cleaned) = send_request(
        &app,
        "POST",
        &format!("/api/v1/playlists/{pl_id}/cleanup"),
        None,
        Some(&alice_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cleaned["removed_count"], 1);
    assert_eq!(cleaned["playlist"]["stale_count"], 0);
    assert_eq!(cleaned["playlist"]["item_count"], 2);

    // Bob cannot see or reorder Alice's playlist
    let (st, bob_pls) = send_request(&app, "GET", "/api/v1/playlists", None, Some(&bob_tok)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bob_pls["playlists"].as_array().unwrap().len(), 0);
    let (st, _) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/playlists/{pl_id}/reorder"),
        Some(serde_json::json!({ "item_ids": [item0] })),
        Some(&bob_tok),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 4. Personalized "Because you watched..." Recommendations & Per-Profile Taste Isolation
    let (st, _) = send_request(
        &app,
        "POST",
        "/api/v1/media/watch-history/completed",
        Some(serde_json::json!({ "media_id": "mov_blade", "duration_secs": 7200 })),
        Some(&alice_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, alice_recs) = send_request(
        &app,
        "GET",
        "/api/v1/media/recommendations",
        None,
        Some(&alice_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(alice_recs["reason"]
        .as_str()
        .unwrap()
        .contains("Blade Runner 2049"));
    let rec_items = alice_recs["items"].as_array().unwrap();
    assert!(!rec_items.is_empty());
    assert_eq!(rec_items[0]["id"], "mov_dune");

    // Bob has empty watch history -> generic "Top picks across your library" (does not leak Alice's Blade Runner watch)
    let (st, bob_recs) = send_request(
        &app,
        "GET",
        "/api/v1/media/recommendations",
        None,
        Some(&bob_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bob_recs["reason"], "Top picks across your library");

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[allow(clippy::too_many_arguments)]
fn build_exif_app1_segment(
    make: &str,
    model: &str,
    lens: &str,
    date_orig: &str,
    iso: u16,
    f_num_x10: u32,
    focal_mm: u32,
    lat_deg: f64,
    lon_deg: f64,
    alt_m: u32,
) -> Vec<u8> {
    fn push_entry(ifd: &mut Vec<u8>, tag: u16, ty: u16, count: u32, val_or_off: u32) {
        ifd.extend_from_slice(&tag.to_le_bytes());
        ifd.extend_from_slice(&ty.to_le_bytes());
        ifd.extend_from_slice(&count.to_le_bytes());
        ifd.extend_from_slice(&val_or_off.to_le_bytes());
    }
    fn push_str(data: &mut Vec<u8>, base_offset: usize, s: &str) -> (u32, u32) {
        let off = (base_offset + data.len()) as u32;
        data.extend_from_slice(s.as_bytes());
        data.push(0);
        ((s.len() + 1) as u32, off)
    }
    fn push_rat(data: &mut Vec<u8>, base_offset: usize, num: u32, den: u32) -> u32 {
        let off = (base_offset + data.len()) as u32;
        data.extend_from_slice(&num.to_le_bytes());
        data.extend_from_slice(&den.to_le_bytes());
        off
    }
    fn dms(abs_deg: f64) -> [(u32, u32); 3] {
        let d = abs_deg.floor() as u32;
        let rem_m = (abs_deg - f64::from(d)) * 60.0;
        let m = rem_m.floor() as u32;
        let s = ((rem_m - f64::from(m)) * 60.0 * 100.0).round() as u32;
        [(d, 1), (m, 1), (s, 100)]
    }

    // Build TIFF payload: Header (8 bytes) + IFD0 + ExifIFD + GPSIFD + Data heap
    let ifd0_count = 4u16; // Make, Model, ExifIFDPtr, GPSIFDPtr
    let exif_count = 5u16; // ExposureTime, FNumber, ISO, DateTimeOriginal, FocalLength, + LensModel => 6
    let exif_count = exif_count + 1;
    let gps_count = 6u16; // LatRef, Lat, LonRef, Lon, AltRef, Alt

    let ifd0_off = 8usize;
    let ifd0_size = 2 + (ifd0_count as usize) * 12 + 4;
    let exif_off = ifd0_off + ifd0_size;
    let exif_size = 2 + (exif_count as usize) * 12 + 4;
    let gps_off = exif_off + exif_size;
    let gps_size = 2 + (gps_count as usize) * 12 + 4;
    let data_base = gps_off + gps_size;

    let mut data = Vec::new();
    let (make_cnt, make_off) = push_str(&mut data, data_base, make);
    let (model_cnt, model_off) = push_str(&mut data, data_base, model);
    let (lens_cnt, lens_off) = push_str(&mut data, data_base, lens);
    let (date_cnt, date_off) = push_str(&mut data, data_base, date_orig);
    let exp_off = push_rat(&mut data, data_base, 1, 250);
    let fnum_off = push_rat(&mut data, data_base, f_num_x10, 10);
    let foc_off = push_rat(&mut data, data_base, focal_mm * 10, 10);

    let lat_dms = dms(lat_deg.abs());
    let lat_off = push_rat(&mut data, data_base, lat_dms[0].0, lat_dms[0].1);
    let _ = push_rat(&mut data, data_base, lat_dms[1].0, lat_dms[1].1);
    let _ = push_rat(&mut data, data_base, lat_dms[2].0, lat_dms[2].1);

    let lon_dms = dms(lon_deg.abs());
    let lon_off = push_rat(&mut data, data_base, lon_dms[0].0, lon_dms[0].1);
    let _ = push_rat(&mut data, data_base, lon_dms[1].0, lon_dms[1].1);
    let _ = push_rat(&mut data, data_base, lon_dms[2].0, lon_dms[2].1);

    let alt_off = push_rat(&mut data, data_base, alt_m, 1);

    let mut tiff = Vec::with_capacity(data_base + data.len());
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&(ifd0_off as u32).to_le_bytes());

    // IFD0
    tiff.extend_from_slice(&ifd0_count.to_le_bytes());
    push_entry(&mut tiff, 0x010F, 2, make_cnt, make_off);
    push_entry(&mut tiff, 0x0110, 2, model_cnt, model_off);
    push_entry(&mut tiff, 0x8769, 4, 1, exif_off as u32);
    push_entry(&mut tiff, 0x8825, 4, 1, gps_off as u32);
    tiff.extend_from_slice(&0u32.to_le_bytes());

    // ExifIFD
    tiff.extend_from_slice(&exif_count.to_le_bytes());
    push_entry(&mut tiff, 0x829A, 5, 1, exp_off);
    push_entry(&mut tiff, 0x829D, 5, 1, fnum_off);
    push_entry(&mut tiff, 0x8827, 3, 1, u32::from(iso));
    push_entry(&mut tiff, 0x9003, 2, date_cnt, date_off);
    push_entry(&mut tiff, 0x920A, 5, 1, foc_off);
    push_entry(&mut tiff, 0xA434, 2, lens_cnt, lens_off);
    tiff.extend_from_slice(&0u32.to_le_bytes());

    // GPSIFD
    let lat_ref = if lat_deg >= 0.0 { b'N' } else { b'S' };
    let lon_ref = if lon_deg >= 0.0 { b'E' } else { b'W' };
    tiff.extend_from_slice(&gps_count.to_le_bytes());
    push_entry(
        &mut tiff,
        0x0001,
        2,
        2,
        u32::from_le_bytes([lat_ref, 0, 0, 0]),
    );
    push_entry(&mut tiff, 0x0002, 5, 3, lat_off);
    push_entry(
        &mut tiff,
        0x0003,
        2,
        2,
        u32::from_le_bytes([lon_ref, 0, 0, 0]),
    );
    push_entry(&mut tiff, 0x0004, 5, 3, lon_off);
    push_entry(&mut tiff, 0x0005, 1, 1, 0);
    push_entry(&mut tiff, 0x0006, 5, 1, alt_off);
    tiff.extend_from_slice(&0u32.to_le_bytes());

    tiff.extend_from_slice(&data);

    let payload_len = (2 + 6 + tiff.len()) as u16;
    let mut app1 = Vec::with_capacity(2 + 2 + 6 + tiff.len());
    app1.extend_from_slice(&[0xFF, 0xE1]);
    app1.extend_from_slice(&payload_len.to_be_bytes());
    app1.extend_from_slice(b"Exif\0\0");
    app1.extend_from_slice(&tiff);
    app1
}

fn create_jpeg_with_exif(dest: &std::path::Path, app1: &[u8]) {
    let raw_jpg = dest.with_extension("raw.jpg");
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=#2563eb:s=640x480",
            "-frames:v",
            "1",
        ])
        .arg(&raw_jpg)
        .status()
        .expect("ffmpeg must be available");
    assert!(status.success(), "ffmpeg failed to synthesize base JPEG");
    let raw = std::fs::read(&raw_jpg).unwrap();
    let _ = std::fs::remove_file(&raw_jpg);
    assert!(raw.starts_with(&[0xFF, 0xD8]));
    let mut out = Vec::with_capacity(raw.len() + app1.len());
    out.extend_from_slice(&raw[..2]);
    out.extend_from_slice(app1);
    out.extend_from_slice(&raw[2..]);
    std::fs::write(dest, out).unwrap();
}

#[tokio::test]
async fn test_subphase_4_1_1_photo_exif_gps_webp_thumbs_timeline_and_map_isolation() {
    use umh_storage::{db::SqliteDb, manager::EnrollRootRequest, StorageAccessMode, StorageClass};

    let temp_dir = std::env::temp_dir().join("umh_subphase_4_1_1_photos_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let public_root = temp_dir.join("public_photos");
    let private_root = temp_dir.join("private_photos");
    std::fs::create_dir_all(&public_root).unwrap();
    std::fs::create_dir_all(&private_root).unwrap();

    // Photo 1: Tokyo JPEG with EXIF + GPS (2025-07-14 16:30:00)
    let tokyo_path = public_root.join("tokyo_crossing.jpg");
    let tokyo_app1 = build_exif_app1_segment(
        "Fujifilm",
        "X-T5",
        "XF 35mm F1.4",
        "2025:07:14 16:30:00",
        400,
        20,
        35,
        35.6762,
        139.6503,
        42,
    );
    create_jpeg_with_exif(&tokyo_path, &tokyo_app1);

    // Photo 2: PNG without EXIF/GPS on 2025-07-14 (file mtime fallback / valid PNG)
    let morning_png = public_root.join("morning_sketch.png");
    let png_status = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=#10b981:s=320x240",
            "-frames:v",
            "1",
        ])
        .arg(&morning_png)
        .status()
        .expect("ffmpeg png");
    assert!(png_status.success());

    // Photo 3: Private Paris JPEG with EXIF + GPS (2025-08-01 12:00:00)
    let paris_path = private_root.join("paris_seine.jpg");
    let paris_app1 = build_exif_app1_segment(
        "Sony",
        "A7CR",
        "FE 24mm F1.4 GM",
        "2025:08:01 12:00:00",
        100,
        28,
        24,
        48.8566,
        2.3522,
        35,
    );
    create_jpeg_with_exif(&paris_path, &paris_app1);

    let db = SqliteDb::open_and_migrate(&temp_dir.join("umh.db"))
        .await
        .unwrap();
    let state = AppState::new(
        umh_api::ApiServerConfig::test_config(),
        umh_crypto::identity::DeviceIdentityKeypair::generate(),
        Some(db),
    )
    .with_artwork_dir(temp_dir.join("artwork"));

    let app = build_router(state.clone());
    let admin_tok = create_auth_token(&state, "photo_admin", AccountRole::SuperAdmin);
    let viewer_acc = state
        .account_manager
        .create_account(
            "photo_viewer",
            "SuperSecurePass123!",
            AccountRole::StandardUser,
        )
        .unwrap();
    let viewer_tok = state
        .session_token_manager
        .create_session(
            &viewer_acc.id,
            None,
            "dev_photo_viewer",
            AccountRole::StandardUser,
        )
        .unwrap()
        .access_token;

    let r_pub = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Public Photos".to_string(),
                path: public_root.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "test_host",
        )
        .await
        .unwrap();
    let _r_priv = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Private Photos".to_string(),
                path: private_root.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "test_host",
        )
        .await
        .unwrap();

    // Viewer can ONLY access Public Photos
    let (st, _) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/storage/roots/{}/acl", r_pub.root_id),
        Some(serde_json::json!({
            "principal_type": "account",
            "principal_id": viewer_acc.id,
            "permission": "read_only"
        })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Trigger full scan
    let (st, _) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({ "force_rescan": true })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);

    // Wait for scan completion
    for _ in 0..40 {
        let (_, prog) = send_request(
            &app,
            "GET",
            "/api/v1/media/scan/status",
            None,
            Some(&admin_tok),
        )
        .await;
        if prog["is_scanning"] == serde_json::json!(false)
            && prog["total_files_scanned"].as_u64().unwrap_or(0) >= 3
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    // 1. Admin /timeline -> 3 photos, 2 geotagged, Paris (2025-08-01) before Tokyo (2025-07-14)
    let (st, admin_tl) = send_request(
        &app,
        "GET",
        "/api/v1/media/photos/timeline",
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(admin_tl["total"], 3);
    assert_eq!(admin_tl["gps_count"], 2);
    let photos = admin_tl["photos"].as_array().unwrap();
    let paris_pos = photos
        .iter()
        .position(|p| p["title"] == "paris seine")
        .expect("paris photo scanned");
    let tokyo_pos = photos
        .iter()
        .position(|p| p["title"] == "tokyo crossing")
        .expect("tokyo photo scanned");
    let tokyo = &photos[tokyo_pos];
    assert_eq!(tokyo["camera_make"], "Fujifilm");
    assert_eq!(tokyo["camera_model"], "X-T5");
    assert_eq!(tokyo["lens_model"], "XF 35mm F1.4");
    assert_eq!(tokyo["iso"], 400);
    assert_eq!(tokyo["width"], 640);
    assert_eq!(tokyo["height"], 480);
    assert_eq!(tokyo["has_gps"], true);
    assert!((tokyo["gps_latitude"].as_f64().unwrap() - 35.6762).abs() < 0.001);
    assert!((tokyo["gps_longitude"].as_f64().unwrap() - 139.6503).abs() < 0.001);
    assert!(
        paris_pos < tokyo_pos,
        "2025-08-01 must sort before 2025-07-14"
    );

    let paris_id = photos[paris_pos]["id"].as_str().unwrap().to_string();
    let tokyo_id = tokyo["id"].as_str().unwrap().to_string();

    let buckets = admin_tl["buckets"].as_array().unwrap();
    let paris_bucket_idx = buckets
        .iter()
        .position(|b| b["key"] == "2025-08-01")
        .expect("2025-08-01 bucket present");
    let tokyo_bucket_idx = buckets
        .iter()
        .position(|b| b["key"] == "2025-07-14")
        .expect("2025-07-14 bucket present");
    assert!(paris_bucket_idx < tokyo_bucket_idx);

    // 2. Viewer /timeline -> only 2 public photos (private Paris excluded)
    let (st, viewer_tl) = send_request(
        &app,
        "GET",
        "/api/v1/media/photos/timeline",
        None,
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(viewer_tl["total"], 2);
    assert_eq!(viewer_tl["gps_count"], 1);

    // 3. /map endpoint respects geotagging & ACL isolation
    let (st, admin_map) = send_request(
        &app,
        "GET",
        "/api/v1/media/photos/map",
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(admin_map["total_geotagged"], 2);

    let (st, viewer_map) = send_request(
        &app,
        "GET",
        "/api/v1/media/photos/map",
        None,
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(viewer_map["total_geotagged"], 1);
    assert_eq!(viewer_map["pins"][0]["id"], tokyo_id);

    // 4. WebP 320px/1080px thumbnail pyramid generation & disk cache MISS -> HIT + ACL deny
    let thumb_url = format!("/api/v1/media/photos/{tokyo_id}/thumbnail?size=320");
    let req1 = Request::builder()
        .method("GET")
        .uri(&thumb_url)
        .header(header::AUTHORIZATION, format!("Bearer {viewer_tok}"))
        .body(Body::empty())
        .unwrap();
    let res1 = app.clone().oneshot(req1).await.unwrap();
    assert_eq!(res1.status(), StatusCode::OK);
    assert_eq!(
        res1.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/webp"
    );
    assert_eq!(res1.headers().get("x-umh-thumb-cache").unwrap(), "MISS");
    let webp_bytes = res1.into_body().collect().await.unwrap().to_bytes();
    assert!(webp_bytes.starts_with(b"RIFF") && &webp_bytes[8..12] == b"WEBP");

    let req2 = Request::builder()
        .method("GET")
        .uri(&thumb_url)
        .header(header::AUTHORIZATION, format!("Bearer {viewer_tok}"))
        .body(Body::empty())
        .unwrap();
    let res2 = app.clone().oneshot(req2).await.unwrap();
    assert_eq!(res2.status(), StatusCode::OK);
    assert_eq!(res2.headers().get("x-umh-thumb-cache").unwrap(), "HIT");

    // 1080px pyramid tier
    let req3 = Request::builder()
        .method("GET")
        .uri(format!(
            "/api/v1/media/photos/{tokyo_id}/thumbnail?size=1080"
        ))
        .header(header::AUTHORIZATION, format!("Bearer {viewer_tok}"))
        .body(Body::empty())
        .unwrap();
    let res3 = app.clone().oneshot(req3).await.unwrap();
    assert_eq!(res3.status(), StatusCode::OK);
    assert_eq!(
        res3.headers().get(header::CONTENT_TYPE).unwrap(),
        "image/webp"
    );

    // Viewer denied thumbnail of private Paris photo
    let (st, _) = send_request(
        &app,
        "GET",
        &format!("/api/v1/media/photos/{paris_id}/thumbnail?size=320"),
        None,
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_subphase_4_1_2_photo_albums_streaming_zip_batch_ops_and_non_destructive_editor() {
    use umh_storage::{db::SqliteDb, manager::EnrollRootRequest, StorageAccessMode, StorageClass};

    let temp_dir = std::env::temp_dir().join("umh_subphase_4_1_2_photos_ops_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let rw_root = temp_dir.join("rw_photos");
    let ro_root = temp_dir.join("ro_photos");
    std::fs::create_dir_all(rw_root.join("sub_a")).unwrap();
    std::fs::create_dir_all(rw_root.join("sub_b")).unwrap();
    std::fs::create_dir_all(&ro_root).unwrap();

    // Two distinct directories with identical filename to verify ZIP filename deduplication
    let p1_path = rw_root.join("sub_a").join("sunset.jpg");
    let p2_path = rw_root.join("sub_b").join("sunset.jpg");
    let ro_path = ro_root.join("immutable_archive.jpg");

    let app1_tokyo = build_exif_app1_segment(
        "Fujifilm",
        "X-T5",
        "XF 35mm F1.4",
        "2025:07:14 16:30:00",
        400,
        20,
        35,
        35.6762,
        139.6503,
        42,
    );
    let app1_paris = build_exif_app1_segment(
        "Sony",
        "A7CR",
        "FE 24mm F1.4 GM",
        "2025:08:01 12:00:00",
        100,
        28,
        24,
        48.8566,
        2.3522,
        35,
    );
    create_jpeg_with_exif(&p1_path, &app1_tokyo);
    create_jpeg_with_exif(&p2_path, &app1_paris);
    create_jpeg_with_exif(&ro_path, &app1_tokyo);

    let orig_p1_bytes = std::fs::read(&p1_path).unwrap();
    let orig_p1_hash = blake3::hash(&orig_p1_bytes);

    let db = SqliteDb::open_and_migrate(&temp_dir.join("umh.db"))
        .await
        .unwrap();
    let state = AppState::new(
        umh_api::ApiServerConfig::test_config(),
        umh_crypto::identity::DeviceIdentityKeypair::generate(),
        Some(db),
    )
    .with_artwork_dir(temp_dir.join("artwork"));

    let app = build_router(state.clone());
    let admin_tok = create_auth_token(&state, "ops_admin", AccountRole::SuperAdmin);
    let viewer_acc = state
        .account_manager
        .create_account(
            "ops_viewer",
            "SuperSecurePass123!",
            AccountRole::StandardUser,
        )
        .unwrap();
    let viewer_tok = state
        .session_token_manager
        .create_session(
            &viewer_acc.id,
            None,
            "dev_ops_viewer",
            AccountRole::StandardUser,
        )
        .unwrap()
        .access_token;

    let r_rw = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "RW Gallery".into(),
                path: rw_root.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(true),
            },
            "test_host",
        )
        .await
        .unwrap();
    let _r_ro = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "RO Archive".into(),
                path: ro_root.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadOnly),
                quota_bytes: None,
                versioning_enabled: Some(true),
            },
            "test_host",
        )
        .await
        .unwrap();

    // Grant viewer read_only ONLY on r_rw so ro_root stays hidden from viewer
    let (st, _) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/storage/roots/{}/acl", r_rw.root_id),
        Some(serde_json::json!({
            "principal_type": "account",
            "principal_id": viewer_acc.id,
            "permission": "read_only"
        })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Scan catalog
    let (st, _) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({ "force_rescan": true })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    for _ in 0..40 {
        let (_, prog) = send_request(
            &app,
            "GET",
            "/api/v1/media/scan/status",
            None,
            Some(&admin_tok),
        )
        .await;
        if prog["is_scanning"] == serde_json::json!(false)
            && prog["total_files_scanned"].as_u64().unwrap_or(0) >= 3
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let (_, tl) = send_request(
        &app,
        "GET",
        "/api/v1/media/photos/timeline",
        None,
        Some(&admin_tok),
    )
    .await;
    let photos = tl["photos"].as_array().unwrap();
    assert_eq!(photos.len(), 3);
    let p1_id = photos
        .iter()
        .find(|p| p["file_id"].as_str().unwrap().contains("sub_a"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let p2_id = photos
        .iter()
        .find(|p| p["file_id"].as_str().unwrap().contains("sub_b"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let ro_id = photos
        .iter()
        .find(|p| p["file_id"].as_str().unwrap().contains("immutable_archive"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 1. Albums CRUD + Profile Isolation + ACL guard
    let (st, created_alb) = send_request(
        &app,
        "POST",
        "/api/v1/photos/albums",
        Some(serde_json::json!({
            "name": "World Sunsets",
            "description": "Best evening shots",
            "photo_ids": [p1_id]
        })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let alb_id = created_alb["id"].as_str().unwrap().to_string();
    assert_eq!(created_alb["photo_count"], 1);
    assert_eq!(created_alb["cover_photo_id"], p1_id);

    // Viewer cannot access admin's album nor add forbidden ro_id photo
    let (st, viewer_albs) = send_request(
        &app,
        "GET",
        "/api/v1/photos/albums",
        None,
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(viewer_albs["albums"].as_array().unwrap().len(), 0);

    let (st, _) = send_request(
        &app,
        "POST",
        "/api/v1/photos/albums",
        Some(serde_json::json!({ "name": "Stolen", "photo_ids": [ro_id] })),
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, updated_alb) = send_request(
        &app,
        "POST",
        &format!("/api/v1/photos/albums/{alb_id}/items"),
        Some(serde_json::json!({ "photo_ids": [p2_id] })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(updated_alb["photo_count"], 2);

    let (st, reordered_alb) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/photos/albums/{alb_id}/reorder"),
        Some(serde_json::json!({ "photo_ids": [p2_id, p1_id] })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(reordered_alb["photos"][0]["id"], p2_id);

    // 2. Streaming Batch ZIP Download (PKZIP structure + deduplicated filenames + ACL guard)
    let (st, _) = send_request(
        &app,
        "POST",
        "/api/v1/photos/batch/download",
        Some(serde_json::json!({ "photo_ids": [ro_id] })),
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let zip_req = Request::builder()
        .method("POST")
        .uri("/api/v1/photos/batch/download")
        .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_vec(&serde_json::json!({
                "photo_ids": [p1_id, p2_id],
                "archive_name": "sunsets"
            }))
            .unwrap(),
        ))
        .unwrap();
    let zip_res = app.clone().oneshot(zip_req).await.unwrap();
    assert_eq!(zip_res.status(), StatusCode::OK);
    assert_eq!(
        zip_res.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/zip"
    );
    let zip_bytes = zip_res.into_body().collect().await.unwrap().to_bytes();
    assert!(
        zip_bytes.starts_with(b"PK\x03\x04"),
        "missing ZIP local header"
    );
    assert!(
        zip_bytes.windows(4).any(|w| w == b"PK\x05\x06"),
        "missing ZIP EOCD signature"
    );
    let zip_str = String::from_utf8_lossy(&zip_bytes);
    assert!(zip_str.contains("sunset.jpg") && zip_str.contains("sunset (2).jpg"));
    assert!(zip_bytes
        .windows(orig_p1_bytes.len())
        .any(|w| w == orig_p1_bytes.as_slice()));

    // 3. Batch Tagging
    let (st, tag_res) = send_request(
        &app,
        "POST",
        "/api/v1/photos/batch/tag",
        Some(serde_json::json!({ "photo_ids": [p1_id, p2_id], "tag": "GoldenHour" })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tag_res["tagged_count"], 2);
    assert_eq!(tag_res["tag"], "goldenhour");

    // 4. ReadOnly Protection: ReadOnly photo blocks batch delete and edit save cleanly
    let (st, ro_vers) = send_request(
        &app,
        "GET",
        &format!("/api/v1/photos/{ro_id}/versions"),
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ro_vers["is_readonly"], true);

    let (st, ro_del) = send_request(
        &app,
        "POST",
        "/api/v1/photos/batch/delete",
        Some(serde_json::json!({ "photo_ids": [ro_id] })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert_eq!(ro_del["error"]["code"], "READ_ONLY_VIOLATION");
    assert!(ro_path.exists());

    // 5. Non-Destructive Editor Save (Copy Mode + VFS Versioned Mode + Original Restore)
    let boundary = "----UMHBOUNDARY412";
    let mut edited_payload = orig_p1_bytes.clone();
    edited_payload.extend_from_slice(b"\n<!-- edited -->");

    let build_edit_multipart = |mode: &str, bytes: &[u8]| -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"mode\"\r\n\r\n{mode}\r\n"
            )
            .as_bytes(),
        );
        b.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"format\"\r\n\r\njpg\r\n"
            )
            .as_bytes(),
        );
        b.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"edit.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n").as_bytes());
        b.extend_from_slice(bytes);
        b.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        b
    };

    // Attempt edit save on ReadOnly photo -> 403 READ_ONLY_VIOLATION
    let ro_edit_req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/photos/{ro_id}/edit"))
        .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(build_edit_multipart("copy", &edited_payload)))
        .unwrap();
    let ro_edit_res = app.clone().oneshot(ro_edit_req).await.unwrap();
    assert_eq!(ro_edit_res.status(), StatusCode::FORBIDDEN);

    // Save Edited Copy on ReadWrite p1 -> creates sunset.edited.jpg & preserves original hash
    let copy_req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/photos/{p1_id}/edit"))
        .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(build_edit_multipart("copy", &edited_payload)))
        .unwrap();
    let copy_res = app.clone().oneshot(copy_req).await.unwrap();
    assert_eq!(copy_res.status(), StatusCode::OK);
    let copy_json: Value =
        serde_json::from_slice(&copy_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(copy_json["saved_mode"], "copy");
    let copy_id = copy_json["photo"]["id"].as_str().unwrap().to_string();
    assert_eq!(copy_json["photo"]["has_gps"], true);
    assert!(rw_root.join("sub_a").join("sunset.edited.jpg").exists());
    assert_eq!(
        blake3::hash(&std::fs::read(&p1_path).unwrap()),
        orig_p1_hash
    );

    // Save New Version on ReadWrite p1 -> archives original in `.umh-versions`, then Restore brings exact original hash back!
    let ver_req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/photos/{p1_id}/edit"))
        .header(header::AUTHORIZATION, format!("Bearer {admin_tok}"))
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(build_edit_multipart("version", &edited_payload)))
        .unwrap();
    let ver_res = app.clone().oneshot(ver_req).await.unwrap();
    assert_eq!(ver_res.status(), StatusCode::OK);
    let ver_json: Value =
        serde_json::from_slice(&ver_res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(ver_json["saved_mode"], "version");
    let versions = ver_json["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 1);
    assert_ne!(
        blake3::hash(&std::fs::read(&p1_path).unwrap()),
        orig_p1_hash
    );

    let ver_ts = versions[0]["version_timestamp_ms"].as_u64().unwrap();
    let (st, rest_json) = send_request(
        &app,
        "POST",
        &format!("/api/v1/photos/{p1_id}/versions/restore"),
        Some(serde_json::json!({ "version_timestamp_ms": ver_ts })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rest_json["status"], "restored");
    assert_eq!(
        blake3::hash(&std::fs::read(&p1_path).unwrap()),
        orig_p1_hash,
        "Restore must recover byte-for-byte original photo"
    );

    // 6. Batch Delete removes only the edited copy on RW root cleanly
    let (st, del_ok) = send_request(
        &app,
        "POST",
        "/api/v1/photos/batch/delete",
        Some(serde_json::json!({ "photo_ids": [copy_id] })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(del_ok["deleted_count"], 1);
    assert!(!rw_root.join("sub_a").join("sunset.edited.jpg").exists());

    // Delete Album cleanly
    let (st, _) = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/photos/albums/{alb_id}"),
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

fn create_synthetic_scene_jpeg(
    dest: &std::path::Path,
    sky_rgb: (u8, u8, u8),
    ground_rgb: (u8, u8, u8),
    with_face: bool,
) {
    // Write a 64x64 PPM P6 image and convert to real JPEG cleanly via FFmpeg
    let (w, h) = (64usize, 64usize);
    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    for y in 0..h {
        for x in 0..w {
            let (mut r, mut g, mut b) = if y < 22 { sky_rgb } else { ground_rgb };
            if with_face && (18..42).contains(&y) && (20..44).contains(&x) {
                // Realistic skin-tone face rectangle so face detector extracts 128-D face cluster
                r = 212;
                g = 142;
                b = 104;
            }
            ppm.push(r);
            ppm.push(g);
            ppm.push(b);
        }
    }
    let ppm_path = dest.with_extension("ppm");
    std::fs::write(&ppm_path, &ppm).unwrap();
    let status = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(&ppm_path)
        .arg(dest)
        .status()
        .expect("ffmpeg converts PPM to JPEG");
    let _ = std::fs::remove_file(&ppm_path);
    assert!(status.success());
}

#[tokio::test]
async fn test_subphase_4_2_1_local_onnx_face_clustering_semantic_search_governor_and_acl() {
    use std::sync::Arc;
    use umh_ai::{
        encode_linear_onnx_model, AiConfig, AiManager, LocalAiEngine, PrivacyConsentGate,
    };
    use umh_storage::{db::SqliteDb, manager::EnrollRootRequest, StorageAccessMode, StorageClass};

    let temp_dir = std::env::temp_dir().join("umh_subphase_4_2_1_local_ai_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let public_dir = temp_dir.join("public");
    let private_dir = temp_dir.join("private");
    let models_dir = temp_dir.join("models");
    std::fs::create_dir_all(&public_dir).unwrap();
    std::fs::create_dir_all(&private_dir).unwrap();
    std::fs::create_dir_all(&models_dir).unwrap();

    // Synthesize two scene photos in public_dir (Beach portrait w/ face, Dark night forest), plus 1 private beach w/ face
    create_synthetic_scene_jpeg(
        &public_dir.join("coastal_vacation.jpg"),
        (70, 165, 245),
        (232, 220, 145),
        true,
    );
    create_synthetic_scene_jpeg(
        &public_dir.join("midnight_forest.jpg"),
        (12, 22, 18),
        (18, 42, 24),
        false,
    );
    create_synthetic_scene_jpeg(
        &private_dir.join("secret_shore.jpg"),
        (70, 165, 245),
        (232, 220, 145),
        true,
    );

    // Install real local binary .onnx scene classifier classifying class 0 ("beach") high on bright blue/sand
    let mut weights = vec![0.0f32; 10 * 3];
    weights[0] = 0.6;
    weights[1] = 0.6;
    weights[2] = 1.4;
    std::fs::write(
        models_dir.join("vision_scene.onnx"),
        encode_linear_onnx_model("umh_vision_scene", 3, &weights, &[0.0; 10], true),
    )
    .unwrap();

    let db = SqliteDb::open_and_migrate(&temp_dir.join("umh.db"))
        .await
        .unwrap();

    // 1. Verify Default Disabled Invariant -> 0 MB AI RAM overhead & 403 AI_DISABLED
    let disabled_state = AppState::new(
        umh_api::ApiServerConfig::test_config(),
        umh_crypto::identity::DeviceIdentityKeypair::generate(),
        Some(db.clone()),
    );
    let disabled_app = build_router(disabled_state.clone());
    let disabled_tok = create_auth_token(&disabled_state, "ai_dis_admin", AccountRole::SuperAdmin);

    let (st, st_json) = send_request(
        &disabled_app,
        "GET",
        "/api/v1/ai/status",
        None,
        Some(&disabled_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(st_json["enabled"], false);
    assert_eq!(st_json["estimated_ai_ram_mb"], 0.0);

    let (st, idx_dis) = send_request(
        &disabled_app,
        "POST",
        "/api/v1/ai/index",
        Some(serde_json::json!({ "sync": true })),
        Some(&disabled_tok),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert_eq!(idx_dis["error"]["code"], "AI_DISABLED");

    // 2. Enable Local-Only ONNX AI Engine (0 outbound network calls)
    let ai_cfg = AiConfig::local_only(&models_dir);
    let local_engine = LocalAiEngine::new(ai_cfg.clone()).unwrap();
    let ai_mgr = AiManager::with_engine(
        ai_cfg,
        Arc::new(PrivacyConsentGate::new()),
        Arc::new(local_engine),
    );

    let state = AppState::new(
        umh_api::ApiServerConfig::test_config(),
        umh_crypto::identity::DeviceIdentityKeypair::generate(),
        Some(db),
    )
    .with_artwork_dir(temp_dir.join("artwork"))
    .with_ai_manager(ai_mgr);

    let app = build_router(state.clone());
    let admin_tok = create_auth_token(&state, "ai_admin", AccountRole::SuperAdmin);
    let viewer_acc = state
        .account_manager
        .create_account(
            "ai_viewer",
            "SuperSecurePass123!",
            AccountRole::StandardUser,
        )
        .unwrap();
    let viewer_tok = state
        .session_token_manager
        .create_session(
            &viewer_acc.id,
            None,
            "dev_ai_viewer",
            AccountRole::StandardUser,
        )
        .unwrap()
        .access_token;

    let r_pub = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Public AI Photos".into(),
                path: public_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "test_host",
        )
        .await
        .unwrap();
    let _r_priv = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Private AI Photos".into(),
                path: private_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "test_host",
        )
        .await
        .unwrap();

    let (st, _) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/storage/roots/{}/acl", r_pub.root_id),
        Some(serde_json::json!({
            "principal_type": "account",
            "principal_id": viewer_acc.id,
            "permission": "read_only"
        })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Scan catalog
    let (st, _) = send_request(
        &app,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({ "force_rescan": true })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED);
    for _ in 0..40 {
        let (_, prog) = send_request(
            &app,
            "GET",
            "/api/v1/media/scan/status",
            None,
            Some(&admin_tok),
        )
        .await;
        if prog["is_scanning"] == serde_json::json!(false)
            && prog["total_files_scanned"].as_u64().unwrap_or(0) >= 3
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    // Check /api/v1/ai/status reports enabled + vision_scene.onnx detected
    let (st, ai_stat) =
        send_request(&app, "GET", "/api/v1/ai/status", None, Some(&admin_tok)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ai_stat["enabled"], true);
    assert_eq!(ai_stat["zero_outbound_network"], true);
    assert!(ai_stat["onnx_models_detected"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m == "vision_scene.onnx"));

    // 3. Verify playback governor preempts indexing when video playback is active
    state.ai_governor.notify_playback_start();
    let (st, preempt_idx) = send_request(
        &app,
        "POST",
        "/api/v1/ai/index",
        Some(serde_json::json!({ "sync": true })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(preempt_idx["worker"]["preempted_count"], 3);
    assert_eq!(preempt_idx["worker"]["processed_photos"], 0);
    state.ai_governor.notify_playback_stop();

    // 4. Execute synchronous local AI indexing -> classifies beach & night + clusters faces across public + private
    let (st, idx_res) = send_request(
        &app,
        "POST",
        "/api/v1/ai/index",
        Some(serde_json::json!({ "sync": true })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(idx_res["worker"]["processed_photos"], 3);
    assert_eq!(idx_res["worker"]["last_engine_mode"], "onnx+vision");

    // 5. Inspect People Face Clusters -> rename to "Alex", verify ACL hides private photo from viewer!
    let (st, admin_people) =
        send_request(&app, "GET", "/api/v1/photos/people", None, Some(&admin_tok)).await;
    assert_eq!(st, StatusCode::OK);
    let clusters = admin_people["people"].as_array().unwrap();
    assert!(!clusters.is_empty());
    let person_id = clusters[0]["person_id"].as_str().unwrap().to_string();
    assert_eq!(clusters[0]["photo_count"], 2); // coastal_vacation + secret_shore merged cleanly

    let (st, _) = send_request(
        &app,
        "PUT",
        &format!("/api/v1/photos/people/{person_id}"),
        Some(serde_json::json!({ "name": "Alex" })),
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Viewer sees only 1 photo in Alex's cluster (secret_shore hidden by ACL)
    let (st, viewer_people) = send_request(
        &app,
        "GET",
        "/api/v1/photos/people",
        None,
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(viewer_people["people"][0]["name"], "Alex");
    assert_eq!(viewer_people["people"][0]["photo_count"], 1);

    // 6. Semantic search for "beach" & "Alex" enforces ACL isolation
    let (st, admin_search) = send_request(
        &app,
        "GET",
        "/api/v1/ai/search?q=beach",
        None,
        Some(&admin_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(admin_search["hits"].as_array().unwrap().len(), 2);

    let (st, viewer_search) = send_request(
        &app,
        "GET",
        "/api/v1/ai/search?q=Alex%20beach",
        None,
        Some(&viewer_tok),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let viewer_hits = viewer_search["hits"].as_array().unwrap();
    assert_eq!(viewer_hits.len(), 1);
    assert_eq!(viewer_hits[0]["photo"]["title"], "coastal vacation");

    let _ = std::fs::remove_dir_all(&temp_dir);
}
