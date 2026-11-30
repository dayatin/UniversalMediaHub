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
