//! Integration test suite for Streaming REST & HLS endpoints (`FR-STM-001`..`008`, `FR-IAM-008`).

use axum::{
    body::{Body, Bytes},
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_identity::AccountRole;
use umh_media::{
    models::{AudioStreamSummary, MediaVersion, Movie, SubtitleStreamSummary},
    taxonomy::{
        AudioChannels, AudioCodec, ContentRating, Genre, HdrFormat, ResolutionLabel, SubtitleCodec,
    },
    watch_history::PlaybackState,
};
use umh_streaming::matrix::{ClientDeviceProfile, PlaybackRequestOptions};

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
    json_body: Option<Value>,
) -> (StatusCode, HeaderMap, Bytes) {
    let mut builder = Request::builder().method(method).uri(uri);
    for (k, v) in headers {
        builder = builder.header(k, v);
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
        .create_session(&acc.id, None, "dev_stream_client", role)
        .expect("session created");

    pair.access_token
}

fn sample_version(
    version_id: &str,
    video_codec: &str,
    resolution: ResolutionLabel,
    bitrate_kbps: u32,
    audio_codec: AudioCodec,
) -> MediaVersion {
    MediaVersion {
        version_id: version_id.to_string(),
        file_id: format!("file_{version_id}.mp4"),
        host_id: "host_local".to_string(),
        resolution,
        width: 1920,
        height: 1080,
        video_codec: video_codec.to_string(),
        bitrate_kbps,
        hdr: HdrFormat::Sdr,
        frame_rate: 24.0,
        audio_streams: vec![AudioStreamSummary {
            stream_index: 1,
            codec: audio_codec,
            channels: AudioChannels::Stereo,
            language: Some("eng".to_string()),
            title: Some("English Stereo".to_string()),
            bitrate_kbps: Some(192),
            sample_rate_hz: Some(48000),
            is_default: true,
        }],
        subtitle_streams: vec![SubtitleStreamSummary {
            stream_index: 2,
            codec: SubtitleCodec::SubRip,
            language: Some("eng".to_string()),
            title: Some("English SDH".to_string()),
            is_default: false,
            is_forced: false,
            is_sdh: true,
            is_external: false,
            external_path: None,
        }],
        edition: None,
    }
}

fn sample_movie(id: &str, title: &str, versions: Vec<MediaVersion>) -> Movie {
    Movie {
        id: id.to_string(),
        file_id: format!("file_{id}.mp4"),
        title: title.to_string(),
        sort_title: title.to_string(),
        original_title: None,
        release_year: Some(2026),
        duration_secs: 7200,
        overview: Some("Test Movie".to_string()),
        tagline: None,
        content_rating: ContentRating::PG13,
        genres: vec![Genre::Action, Genre::SciFi],
        studio: Some("Universal".to_string()),
        directors: vec!["Director".to_string()],
        writers: vec![],
        cast: vec![],
        poster_path: None,
        backdrop_path: None,
        community_rating: Some(8.5),
        versions,
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

#[tokio::test]
async fn test_playback_decision_evaluation() {
    let state = AppState::test_state();
    let user_token = create_auth_token(&state, "decision_user", AccountRole::StandardUser);
    let app = build_router(state);

    // 1. DirectPlay candidate: Chrome + H.264 / AAC
    let chrome = ClientDeviceProfile::web_chrome();
    let version_h264 = sample_version(
        "v_h264",
        "h264",
        ResolutionLabel::Res1080p,
        4500,
        AudioCodec::Aac,
    );

    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/decision",
        Some(json!({
            "client_profile": chrome,
            "media_version": version_h264,
            "options": PlaybackRequestOptions::default(),
        })),
        Some(&user_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["category"], "DirectPlay");
    assert!(body["is_direct_play"].as_bool().unwrap());
    assert!(!body["consumes_transcode_slot"].as_bool().unwrap());

    // 2. DirectStream candidate: Chrome + MKV container with supported codecs
    let mut version_mkv = sample_version(
        "v_mkv",
        "h264",
        ResolutionLabel::Res1080p,
        4500,
        AudioCodec::Aac,
    );
    version_mkv.file_id = "video.mkv".to_string();

    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/decision",
        Some(json!({
            "client_profile": chrome,
            "media_version": version_mkv,
        })),
        Some(&user_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["category"], "DirectStream");
    assert!(body["is_remux"].as_bool().unwrap());

    // 3. AudioTranscode candidate: Chrome + TrueHD audio
    let version_truehd = sample_version(
        "v_truehd",
        "h264",
        ResolutionLabel::Res1080p,
        4500,
        AudioCodec::TrueHd,
    );

    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/decision",
        Some(json!({
            "client_profile": chrome,
            "media_version": version_truehd,
        })),
        Some(&user_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["category"], "AudioTranscode");
    assert!(body["is_audio_transcode"].as_bool().unwrap());
    assert!(!body["consumes_transcode_slot"].as_bool().unwrap());

    // 4. Prohibited candidate: 4K CPU-only transcoding without GPU acceleration
    let version_4k = sample_version(
        "v_4k",
        "hevc",
        ResolutionLabel::Res2160p_4K,
        25000,
        AudioCodec::Aac,
    );
    let options = PlaybackRequestOptions {
        has_gpu_accel: false,
        force_transcode: true,
        ..Default::default()
    };

    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/decision",
        Some(json!({
            "client_profile": chrome,
            "media_version": version_4k,
            "options": options,
        })),
        Some(&user_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["category"], "Prohibited");
}

#[tokio::test]
async fn test_streaming_session_lifecycle_and_concurrency_bounds() {
    let state = AppState::test_state();
    let user_token = create_auth_token(&state, "stream_user", AccountRole::StandardUser);
    let admin_token = create_auth_token(&state, "stream_admin", AccountRole::HostAdmin);

    let v1 = sample_version(
        "v1",
        "h264",
        ResolutionLabel::Res1080p,
        4500,
        AudioCodec::Aac,
    );
    let movie = sample_movie("mov_matrix", "The Matrix", vec![v1]);
    state.media_catalog.write().unwrap().insert_movie(movie);

    let app = build_router(state.clone());
    let chrome = ClientDeviceProfile::web_chrome();

    // 1. Establish session 1
    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/sessions",
        Some(json!({
            "media_id": "mov_matrix",
            "version_id": "v1",
            "client_profile": chrome,
        })),
        Some(&user_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    let session_id = body["session_id"].as_str().unwrap().to_string();
    assert_eq!(body["media_id"], "mov_matrix");
    assert_eq!(body["version_id"], "v1");
    assert!(body["direct_stream_url"].is_string());
    assert!(body["master_playlist_url"].is_string());

    // 2. Fetch session details
    let (status, details) = send_request(
        &app,
        "GET",
        &format!("/api/v1/streaming/sessions/{session_id}"),
        None,
        Some(&user_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(details["session_id"], session_id);
    assert_eq!(details["state"], "Active");

    // 3. Admin list active sessions
    let (status, active_list) = send_request(
        &app,
        "GET",
        "/api/v1/streaming/sessions",
        None,
        Some(&admin_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(active_list["total_sessions"], 1);

    // 4. Test transcode concurrency ceiling (max 2 concurrent transcodes)
    // Force transcode session 1
    let force_opts = PlaybackRequestOptions {
        force_transcode: true,
        has_gpu_accel: true,
        ..Default::default()
    };

    let (status, tc1) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/sessions",
        Some(json!({
            "media_id": "mov_matrix",
            "version_id": "v1",
            "client_profile": chrome,
            "options": force_opts,
        })),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tc1_id = tc1["session_id"].as_str().unwrap().to_string();

    // Force transcode session 2 (reaches max limit of 2)
    let (status, tc2) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/sessions",
        Some(json!({
            "media_id": "mov_matrix",
            "version_id": "v1",
            "client_profile": chrome,
            "options": force_opts,
        })),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tc2_id = tc2["session_id"].as_str().unwrap().to_string();

    // 3rd transcode session must be rejected with 429
    let (status, reject) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/sessions",
        Some(json!({
            "media_id": "mov_matrix",
            "version_id": "v1",
            "client_profile": chrome,
            "options": force_opts,
        })),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(reject["error"]["code"], "MAX_TRANSCODE_LIMIT_REACHED");

    // 5. Terminate sessions
    let (status, term) = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/streaming/sessions/{tc1_id}"),
        None,
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(term["status"], "terminated");

    let _ = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/streaming/sessions/{tc2_id}"),
        None,
        Some(&user_token),
    )
    .await;
    let _ = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/streaming/sessions/{session_id}"),
        None,
        Some(&user_token),
    )
    .await;
}

#[tokio::test]
async fn test_playback_heartbeat_and_watch_history_synchronization() {
    let state = AppState::test_state();
    let user_token = create_auth_token(&state, "heartbeat_user", AccountRole::StandardUser);

    let v1 = sample_version(
        "v1",
        "h264",
        ResolutionLabel::Res1080p,
        4500,
        AudioCodec::Aac,
    );
    let movie = sample_movie("mov_inception", "Inception", vec![v1]);
    state.media_catalog.write().unwrap().insert_movie(movie);

    let app = build_router(state.clone());
    let chrome = ClientDeviceProfile::web_chrome();

    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/sessions",
        Some(json!({
            "media_id": "mov_inception",
            "version_id": "v1",
            "client_profile": chrome,
        })),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = body["session_id"].as_str().unwrap().to_string();

    // Send heartbeat at 1500 seconds (approx 20% progress -> InProgress)
    let (status, hb) = send_request(
        &app,
        "POST",
        &format!("/api/v1/streaming/sessions/{session_id}/heartbeat"),
        Some(json!({
            "position_secs": 1500.0,
            "is_paused": false,
        })),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(hb["status"], "ok");

    // Verify watch history was updated automatically under the authenticated profile/account ID
    let session_profile_id = state
        .streaming_sessions
        .get_session(&session_id)
        .unwrap()
        .unwrap()
        .profile_id;
    let progress = state
        .watch_history
        .get_progress(&session_profile_id, "mov_inception")
        .expect("watch progress updated");
    assert_eq!(progress.position_secs, 1500);
    assert_eq!(progress.state, PlaybackState::InProgress);

    // Send heartbeat at 7000 seconds (approx 97% progress -> Completed)
    let (status, _) = send_request(
        &app,
        "POST",
        &format!("/api/v1/streaming/sessions/{session_id}/heartbeat"),
        Some(json!({
            "position_secs": 7000.0,
            "is_paused": false,
        })),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let progress = state
        .watch_history
        .get_progress(&session_profile_id, "mov_inception")
        .expect("watch progress updated");
    assert_eq!(progress.state, PlaybackState::Completed);
    assert_eq!(progress.play_count, 1);
}

#[tokio::test]
async fn test_hls_master_and_variant_playlists_and_ts_segments() {
    let state = AppState::test_state();
    let user_token = create_auth_token(&state, "hls_user", AccountRole::StandardUser);

    let v1 = sample_version(
        "v1",
        "h264",
        ResolutionLabel::Res1080p,
        5000,
        AudioCodec::Aac,
    );
    let movie = sample_movie("mov_gladiator", "Gladiator", vec![v1]);
    state.media_catalog.write().unwrap().insert_movie(movie);

    let app = build_router(state.clone());
    let chrome = ClientDeviceProfile::web_chrome();

    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/sessions",
        Some(json!({
            "media_id": "mov_gladiator",
            "version_id": "v1",
            "client_profile": chrome,
        })),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = body["session_id"].as_str().unwrap().to_string();

    // 0. Unauthenticated HLS request -> 401 Unauthorized
    let (status, _, _) = send_raw_request(
        &app,
        "GET",
        &format!("/api/v1/streaming/hls/{session_id}/master.m3u8"),
        vec![],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 1. Fetch HLS Master Playlist using ?token= query authentication
    let (status, headers, bytes) = send_raw_request(
        &app,
        "GET",
        &format!("/api/v1/streaming/hls/{session_id}/master.m3u8?token={user_token}"),
        vec![],
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/vnd.apple.mpegurl"
    );
    let master_text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(master_text.starts_with("#EXTM3U"));
    assert!(master_text.contains("#EXT-X-STREAM-INF:"));
    assert!(master_text.contains("index.m3u8"));

    // 2. Fetch HLS Variant Media Playlist
    let (status, headers, bytes) = send_raw_request(
        &app,
        "GET",
        &format!("/api/v1/streaming/hls/{session_id}/stream_0/index.m3u8?token={user_token}"),
        vec![],
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/vnd.apple.mpegurl"
    );
    let variant_text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(variant_text.starts_with("#EXTM3U"));
    assert!(variant_text.contains("#EXT-X-TARGETDURATION:4"));
    assert!(variant_text.contains("segment_0.ts"));

    // 3. Fetch HLS TS Segment
    let (status, headers, bytes) = send_raw_request(
        &app,
        "GET",
        &format!("/api/v1/streaming/hls/{session_id}/stream_0/segment_0.ts?token={user_token}"),
        vec![],
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get(header::CONTENT_TYPE).unwrap(), "video/mp2t");
    assert!(!bytes.is_empty());
    assert_eq!(bytes[0], 0x47); // Standard MPEG-TS sync byte

    // 4. Reject invalid/traversal segment filename -> 400 Bad Request
    let (status, _, _) = send_raw_request(
        &app,
        "GET",
        &format!("/api/v1/streaming/hls/{session_id}/stream_0/evil.txt?token={user_token}"),
        vec![],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_direct_stream_byte_range_serving_http_206() {
    let state = AppState::test_state();
    let user_token = create_auth_token(&state, "direct_user", AccountRole::StandardUser);

    let v1 = sample_version(
        "v1",
        "h264",
        ResolutionLabel::Res1080p,
        4500,
        AudioCodec::Aac,
    );
    let movie = sample_movie("mov_interstellar", "Interstellar", vec![v1]);
    state.media_catalog.write().unwrap().insert_movie(movie);

    let app = build_router(state);

    // 0. Unauthenticated direct stream -> 401 Unauthorized
    let (status, _, _) = send_raw_request(
        &app,
        "GET",
        "/api/v1/streaming/direct/mov_interstellar/v1",
        vec![],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // 1. Full stream request without Range header -> 200 OK
    let (status, headers, bytes) = send_raw_request(
        &app,
        "GET",
        "/api/v1/streaming/direct/mov_interstellar/v1",
        vec![("Authorization", format!("Bearer {user_token}"))],
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get(header::ACCEPT_RANGES).unwrap(), "bytes");
    assert_eq!(bytes.len(), 1024 * 1024);

    // 2. Byte range request: bytes=0-1023 -> 206 Partial Content
    let (status, headers, bytes) = send_raw_request(
        &app,
        "GET",
        "/api/v1/streaming/direct/mov_interstellar/v1",
        vec![
            ("Range", "bytes=0-1023".to_string()),
            ("Authorization", format!("Bearer {user_token}")),
        ],
        None,
    )
    .await;

    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        headers.get(header::CONTENT_RANGE).unwrap(),
        "bytes 0-1023/1048576"
    );
    assert_eq!(headers.get(header::CONTENT_LENGTH).unwrap(), "1024");
    assert_eq!(bytes.len(), 1024);

    // 3. Middle range request: bytes=5000-9999 -> 206 Partial Content
    let (status, headers, bytes) = send_raw_request(
        &app,
        "GET",
        "/api/v1/streaming/direct/mov_interstellar/v1",
        vec![
            ("Range", "bytes=5000-9999".to_string()),
            ("Authorization", format!("Bearer {user_token}")),
        ],
        None,
    )
    .await;

    assert_eq!(status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        headers.get(header::CONTENT_RANGE).unwrap(),
        "bytes 5000-9999/1048576"
    );
    assert_eq!(headers.get(header::CONTENT_LENGTH).unwrap(), "5000");
    assert_eq!(bytes.len(), 5000);

    // 4. Invalid range request -> 416 Range Not Satisfiable
    let (status, headers, _) = send_raw_request(
        &app,
        "GET",
        "/api/v1/streaming/direct/mov_interstellar/v1",
        vec![
            ("Range", "bytes=99999999-99999999".to_string()),
            ("Authorization", format!("Bearer {user_token}")),
        ],
        None,
    )
    .await;

    assert_eq!(status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(
        headers.get(header::CONTENT_RANGE).unwrap(),
        "bytes */1048576"
    );
}

#[tokio::test]
async fn test_idle_session_pruning_and_subtitles() {
    let state = AppState::test_state();
    let admin_token = create_auth_token(&state, "admin_pruner", AccountRole::HostAdmin);

    let app = build_router(state);

    // 1. Prune idle sessions (admin route)
    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/sessions/prune",
        None,
        Some(&admin_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    // 2. Fetch subtitle stream WebVTT
    let (status, headers, bytes) = send_raw_request(
        &app,
        "GET",
        "/api/v1/streaming/subtitles/mov_test/0",
        vec![("Authorization", format!("Bearer {admin_token}"))],
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "text/vtt; charset=utf-8"
    );
    let vtt_text = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(vtt_text.starts_with("WEBVTT"));
}

#[tokio::test]
async fn test_streaming_capabilities_endpoint_and_gpu_concurrency() {
    use umh_streaming::hwaccel::{HwAccelCapabilities, HwAccelType};

    let state = AppState::test_state();
    let user_token = create_auth_token(&state, "caps_user", AccountRole::StandardUser);
    let app = build_router(state.clone());

    // 1. Default test state reports CPU fallback and 2 max concurrent transcodes
    let (status, body) = send_request(
        &app,
        "GET",
        "/api/v1/streaming/capabilities",
        None,
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["h264_encoder"], "libx264");
    assert_eq!(body["has_gpu_acceleration"], false);
    assert_eq!(body["max_concurrent_transcodes"], 2);
    assert_eq!(body["upscaling"]["client_shader_supported"], true);

    // 2. Updating hardware capabilities (e.g. verified Intel QSV) elevates ceiling to 6
    let qsv_caps = HwAccelCapabilities {
        preferred: HwAccelType::IntelQsv,
        available_engines: vec![HwAccelType::IntelQsv, HwAccelType::CpuFallback],
        has_gpu_acceleration: true,
        max_concurrency: HwAccelType::IntelQsv.recommended_concurrency_ceiling(),
    };
    *state.hwaccel_capabilities.write().unwrap() = qsv_caps.clone();
    state
        .streaming_sessions
        .set_max_concurrent_transcodes(qsv_caps.max_concurrency);

    let (status, body) = send_request(
        &app,
        "GET",
        "/api/v1/streaming/capabilities",
        None,
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["preferred_engine"], "Intel QSV");
    assert_eq!(body["h264_encoder"], "h264_qsv");
    assert_eq!(body["has_gpu_acceleration"], true);
    assert_eq!(body["max_concurrent_transcodes"], 6);
}

#[tokio::test]
async fn test_session_returns_track_lists_and_sidecar_vtt_subtitles() {
    use umh_media::models::SubtitleStreamSummary;
    use umh_media::taxonomy::SubtitleCodec;

    let state = AppState::test_state();
    let user_token = create_auth_token(&state, "track_user", AccountRole::StandardUser);

    let temp_dir = std::env::temp_dir().join("umh_sub_track_test");
    let _ = std::fs::create_dir_all(&temp_dir);
    let vtt_path = temp_dir.join("test.en.vtt");
    let vtt_content = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.000\nHello Universal Media Hub!\n";
    std::fs::write(&vtt_path, vtt_content).unwrap();

    let mut v1 = sample_version(
        "v_tracks",
        "h264",
        ResolutionLabel::Res1080p,
        4500,
        AudioCodec::Aac,
    );
    v1.subtitle_streams.push(SubtitleStreamSummary {
        stream_index: 5,
        codec: SubtitleCodec::WebVtt,
        language: Some("eng".into()),
        title: Some("English CC".into()),
        is_default: true,
        is_forced: false,
        is_sdh: false,
        is_external: true,
        external_path: Some(vtt_path.to_string_lossy().to_string()),
    });
    let movie = sample_movie("mov_subs", "Subtitle Movie", vec![v1]);
    state.media_catalog.write().unwrap().insert_movie(movie);

    let app = build_router(state);
    let chrome = ClientDeviceProfile::web_chrome();

    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/streaming/sessions",
        Some(json!({
            "media_id": "mov_subs",
            "version_id": "v_tracks",
            "client_profile": chrome,
            "options": {
                "selected_audio_index": 1,
                "selected_subtitle_index": 5
            }
        })),
        Some(&user_token),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["audio_streams"].as_array().unwrap().len(), 1);
    assert_eq!(body["subtitle_streams"].as_array().unwrap().len(), 2);
    assert_eq!(body["selected_audio_index"], 1);
    assert_eq!(body["selected_subtitle_index"], 5);

    let req = axum::http::Request::builder()
        .method("GET")
        .uri(format!(
            "/api/v1/streaming/subtitles/mov_subs/5?token={user_token}"
        ))
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(app, req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let raw_vtt = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
    let text = String::from_utf8_lossy(&raw_vtt);
    assert!(text.contains("Hello Universal Media Hub!"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}
