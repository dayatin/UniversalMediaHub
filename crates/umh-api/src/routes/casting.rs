//! LAN Cast, Smart TV Discovery, Remote Playback Handover & Cross-Device Control Endpoints (`FR-NET-003`, `FR-CAST-001`, `FR-CAST-002`).
//!
//! Exposes:
//! - `GET /api/v1/cast/targets` — list cached discovered and manually registered LAN targets.
//! - `POST /api/v1/cast/discover` — trigger an active bounded SSDP + mDNS LAN scan.
//! - `POST /api/v1/cast/targets` — manually register a Smart TV / Chromecast / DLNA / UMH Receiver target.
//! - `DELETE /api/v1/cast/targets/{id}` — remove a registered or cached target.
//! - `GET /api/v1/cast/sessions` — list active remote Cast playback sessions.
//! - `GET /api/v1/cast/sessions/{id}` — inspect an active remote Cast playback session.
//! - `POST /api/v1/cast/handover` — hand off local playback to a LAN target and broadcast state via WebSocket (`cast:<target_id>`).
//! - `POST /api/v1/cast/sessions/{id}/control` — dispatch Play / Pause / Seek / Volume / Mute / Stop commands across DLNA SOAP & WebSocket sync.
//! - `DELETE /api/v1/cast/sessions/{id}` — terminate a remote Cast session and notify subscribers.

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::info;
use umh_networking::{
    build_dlna_soap_action, build_dlna_soap_set_av_transport_uri, dispatch_dlna_soap_command,
    format_dlna_duration_hms, CastProtocol, CastTarget, DiscoverCastResponse,
    RegisterCastTargetRequest,
};

use crate::{
    middleware::{auth::AuthenticatedSession, error::ApiErrorResponse},
    state::AppState,
    ws::{CastSessionStatePayload, WsEvent},
};

/// Optional body for triggering a LAN Cast discovery sweep.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct DiscoverCastRequest {
    /// Scan timeout window in milliseconds (clamped between 150 and 2500 ms; defaults to 650 ms).
    pub timeout_ms: Option<u64>,
}

/// Request payload to hand over playback to a LAN Cast / TV / Receiver target (`FR-CAST-002`).
#[derive(Debug, Clone, Deserialize)]
pub struct HandoverCastRequest {
    /// Target Cast/TV identifier returned by `/api/v1/cast/targets`.
    pub target_id: String,
    /// Catalog media item ID (`movie` or `episode`).
    pub media_id: String,
    /// Media version ID (`"default"` or specific version ID).
    pub version_id: Option<String>,
    /// Display title shown on TV/controller UI.
    pub title: Option<String>,
    /// Display subtitle shown on TV/controller UI.
    pub subtitle: Option<String>,
    /// Initial playback offset in seconds.
    pub position_secs: Option<f64>,
    /// Media duration in seconds.
    pub duration_secs: Option<f64>,
    /// Optional origin base URL (e.g. `"http://192.168.1.10:8080"`) so TV receivers fetch media from the hub's LAN IP.
    pub host_base_url: Option<String>,
    /// Optional active HLS streaming session ID when handing off a transcoded stream.
    pub stream_session_id: Option<String>,
    /// Start playing immediately upon handover (defaults to `true`).
    pub auto_play: Option<bool>,
}

/// Remote transport commands dispatched against an active Cast session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CastControlCommand {
    /// Resume remote playback.
    Play,
    /// Pause remote playback.
    Pause,
    /// Toggle between Playing and Paused.
    TogglePlayPause,
    /// Seek to `position_secs`.
    Seek,
    /// Update target volume in `[0.0, 1.0]`.
    SetVolume,
    /// Toggle mute flag.
    ToggleMute,
    /// Stop and tear down the remote session.
    Stop,
}

/// Request payload for `POST /api/v1/cast/sessions/{id}/control`.
#[derive(Debug, Clone, Deserialize)]
pub struct CastControlRequest {
    /// Transport command to apply.
    pub command: CastControlCommand,
    /// Target offset in seconds (for `Seek`, or optional sync heartbeat).
    pub position_secs: Option<f64>,
    /// Normalized volume in `[0.0, 1.0]` (for `SetVolume`).
    pub volume: Option<f64>,
    /// Optional explicit mute override (for `ToggleMute`).
    pub is_muted: Option<bool>,
}

/// Router constructing all LAN Cast discovery, handover, and remote session control endpoints.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/cast/targets",
            get(list_cast_targets).post(register_cast_target),
        )
        .route("/cast/discover", post(discover_cast_targets))
        .route("/cast/targets/{id}", delete(remove_cast_target))
        .route("/cast/handover", post(handover_cast_playback))
        .route("/cast/sessions", get(list_cast_sessions))
        .route(
            "/cast/sessions/{id}",
            get(get_cast_session).delete(stop_cast_session),
        )
        .route("/cast/sessions/{id}/control", post(control_cast_session))
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn extract_bearer_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn resolve_media_metadata(
    state: &AppState,
    media_id: &str,
    version_id: Option<&str>,
) -> (String, String, String, u32) {
    let Ok(catalog) = state.media_catalog.read() else {
        return (
            version_id.unwrap_or("default").to_string(),
            media_id.to_string(),
            String::new(),
            0,
        );
    };

    if let Some(movie) = catalog.get_movie(media_id) {
        let vid = version_id
            .and_then(|id| movie.versions.iter().find(|v| v.version_id == id))
            .or_else(|| movie.versions.first())
            .map_or_else(
                || version_id.unwrap_or("default").to_string(),
                |v| v.version_id.clone(),
            );
        return (vid, movie.title.clone(), String::new(), movie.duration_secs);
    }

    for series in catalog.all_series() {
        for season in &series.seasons {
            for ep in &season.episodes {
                if ep.id == media_id {
                    let vid = version_id
                        .and_then(|id| ep.versions.iter().find(|v| v.version_id == id))
                        .or_else(|| ep.versions.first())
                        .map_or_else(
                            || version_id.unwrap_or("default").to_string(),
                            |v| v.version_id.clone(),
                        );
                    return (
                        vid,
                        format!("{} — {}", series.title, ep.title),
                        format!(
                            "Season {} • Episode {}",
                            ep.season_number, ep.episode_number
                        ),
                        ep.duration_secs,
                    );
                }
            }
        }
    }

    (
        version_id.unwrap_or("default").to_string(),
        media_id.to_string(),
        String::new(),
        0,
    )
}

/// Lists cached and manually registered LAN Cast targets.
async fn list_cast_targets(
    _session: AuthenticatedSession,
    State(state): State<AppState>,
) -> Json<Vec<CastTarget>> {
    Json(state.cast_discovery.list_targets().await)
}

/// Executes a bounded SSDP + mDNS LAN discovery sweep and returns updated targets.
async fn discover_cast_targets(
    _session: AuthenticatedSession,
    State(state): State<AppState>,
    payload: Option<Json<DiscoverCastRequest>>,
) -> Json<DiscoverCastResponse> {
    let timeout_ms = payload.and_then(|Json(req)| req.timeout_ms).unwrap_or(650);
    Json(state.cast_discovery.discover_lan(timeout_ms).await)
}

/// Manually registers a LAN Smart TV, Chromecast, DLNA, AirPlay, or UMH Receiver target.
async fn register_cast_target(
    _session: AuthenticatedSession,
    State(state): State<AppState>,
    Json(req): Json<RegisterCastTargetRequest>,
) -> Result<(StatusCode, Json<CastTarget>), ApiErrorResponse> {
    let target = state
        .cast_discovery
        .register_manual_target(req)
        .await
        .map_err(|err| ApiErrorResponse::bad_request(err.to_string()))?;

    Ok((StatusCode::CREATED, Json(target)))
}

/// Removes a LAN Cast target by ID.
async fn remove_cast_target(
    _session: AuthenticatedSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiErrorResponse> {
    if !state.cast_discovery.remove_target(&id).await {
        return Err(ApiErrorResponse::not_found(format!(
            "Cast target '{id}' not found"
        )));
    }
    Ok(Json(json!({ "removed": true, "id": id })))
}

/// Hands off playback to a discovered or registered LAN target and broadcasts `cast:<target_id>` via WebSocket.
async fn handover_cast_playback(
    session: AuthenticatedSession,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<HandoverCastRequest>,
) -> Result<(StatusCode, Json<CastSessionStatePayload>), ApiErrorResponse> {
    let target = state
        .cast_discovery
        .get_target(&req.target_id)
        .await
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Cast target '{}' not found", req.target_id))
        })?;

    let media_id = req.media_id.trim();
    if media_id.is_empty() {
        return Err(ApiErrorResponse::bad_request(
            "media_id must not be empty for cast handover",
        ));
    }

    let (resolved_vid, cat_title, cat_subtitle, cat_duration) =
        resolve_media_metadata(&state, media_id, req.version_id.as_deref());

    let title = req
        .title
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or(cat_title);
    let subtitle = req
        .subtitle
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(cat_subtitle);

    let duration_secs = req
        .duration_secs
        .filter(|d| *d > 0.0)
        .unwrap_or_else(|| f64::from(cat_duration));
    let position_secs = req
        .position_secs
        .unwrap_or(0.0)
        .max(0.0)
        .min(if duration_secs > 0.0 {
            duration_secs
        } else {
            f64::MAX
        });

    let base_url = req
        .host_base_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map_or_else(
            || "http://127.0.0.1:8080".to_string(),
            |u| u.trim_end_matches('/').to_string(),
        );

    let token_qs = extract_bearer_token(&headers)
        .map(|t| format!("?token={t}"))
        .unwrap_or_default();

    let stream_path = if let Some(sid) = req
        .stream_session_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        format!("/api/v1/streaming/hls/{sid}/master.m3u8")
    } else {
        format!("/api/v1/streaming/direct/{media_id}/{resolved_vid}")
    };
    let stream_url = format!("{base_url}{stream_path}{token_qs}");

    let mut transport_status = "umh_ws_ready".to_string();
    let auto_play = req.auto_play.unwrap_or(true);

    if target.protocol == CastProtocol::Dlna {
        if let Some(ref control_url) = target.control_url {
            let set_uri_xml = build_dlna_soap_set_av_transport_uri(&stream_url, &title);
            let uri_ok =
                dispatch_dlna_soap_command(control_url, "SetAVTransportURI", &set_uri_xml).await;
            let play_ok = if uri_ok && auto_play {
                let play_xml = build_dlna_soap_action("Play", None);
                let ok = dispatch_dlna_soap_command(control_url, "Play", &play_xml).await;
                if ok && position_secs >= 1.0 {
                    let seek_xml = build_dlna_soap_action(
                        "Seek",
                        Some(&format_dlna_duration_hms(position_secs)),
                    );
                    let _ = dispatch_dlna_soap_command(control_url, "Seek", &seek_xml).await;
                }
                ok
            } else {
                false
            };

            transport_status = if play_ok || uri_ok {
                "dlna_soap_sent".to_string()
            } else {
                "dlna_unreachable_ws_synced".to_string()
            };
        }
    }

    let now_secs = now_epoch_secs();
    let cast_session_id = format!("cast_{}_{:08x}", target.id, rand::random::<u32>());
    let playback_state = if auto_play { "Playing" } else { "Paused" }.to_string();

    let cast_state = CastSessionStatePayload {
        cast_session_id: cast_session_id.clone(),
        target_id: target.id.clone(),
        target_name: target.name.clone(),
        protocol: target.protocol.as_str().to_string(),
        account_id: session.claims.account_id.clone(),
        media_id: media_id.to_string(),
        version_id: resolved_vid,
        title,
        subtitle,
        stream_url,
        playback_state,
        position_secs,
        duration_secs,
        volume: 1.0,
        is_muted: false,
        transport_status,
        updated_epoch_secs: now_secs,
    };

    // Persist active session (replace any previous active session targeting the same TV)
    {
        let mut sessions = state.cast_sessions.write().await;
        sessions.retain(|_, existing| existing.target_id != target.id);
        sessions.insert(cast_session_id.clone(), cast_state.clone());
    }

    // Record watch-history synchronization bookmark at handover position
    let profile_id = session.claims.profile_id.as_deref().unwrap_or("default");
    let now_ts = format!("{now_secs}");
    let wp = state.watch_history.update_progress(
        profile_id,
        media_id,
        position_secs as u32,
        duration_secs as u32,
        Some(&target.id),
        None,
        None,
        false,
        &now_ts,
    );
    // Broadcast handover across WebSocket hub first so paired TVs/mobile apps/tabs receive cast:<target_id> immediately
    state
        .ws_hub
        .publish(WsEvent::cast_session_state(cast_state.clone()));
    state.persist_watch_progress(&wp).await;

    info!(
        cast_session_id = %cast_state.cast_session_id,
        target_id = %cast_state.target_id,
        media_id = %cast_state.media_id,
        position_secs = cast_state.position_secs,
        "Dispatched remote Cast playback handover"
    );

    Ok((StatusCode::CREATED, Json(cast_state)))
}

/// Lists active remote Cast sessions sorted by most recently updated.
async fn list_cast_sessions(
    _session: AuthenticatedSession,
    State(state): State<AppState>,
) -> Json<Vec<CastSessionStatePayload>> {
    let sessions = state.cast_sessions.read().await;
    let mut list: Vec<CastSessionStatePayload> = sessions.values().cloned().collect();
    list.sort_by_key(|b| std::cmp::Reverse(b.updated_epoch_secs));
    Json(list)
}

/// Retrieves a single active remote Cast session.
async fn get_cast_session(
    _session: AuthenticatedSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<CastSessionStatePayload>, ApiErrorResponse> {
    let sessions = state.cast_sessions.read().await;
    sessions
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Cast session '{id}' not found")))
}

/// Applies Play / Pause / Seek / Volume / Mute / Stop commands and broadcasts updated state via WebSocket.
async fn control_cast_session(
    session: AuthenticatedSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<CastControlRequest>,
) -> Result<Json<CastSessionStatePayload>, ApiErrorResponse> {
    let updated = {
        let mut sessions = state.cast_sessions.write().await;
        let current = sessions
            .get_mut(&id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Cast session '{id}' not found")))?;

        if let Some(pos) = req.position_secs {
            let max_dur = if current.duration_secs > 0.0 {
                current.duration_secs
            } else {
                f64::MAX
            };
            current.position_secs = pos.max(0.0).min(max_dur);
        }

        match req.command {
            CastControlCommand::Play => current.playback_state = "Playing".to_string(),
            CastControlCommand::Pause => current.playback_state = "Paused".to_string(),
            CastControlCommand::TogglePlayPause => {
                current.playback_state = if current.playback_state == "Playing" {
                    "Paused".to_string()
                } else {
                    "Playing".to_string()
                };
            }
            CastControlCommand::Seek => {}
            CastControlCommand::SetVolume => {
                if let Some(v) = req.volume {
                    current.volume = v.clamp(0.0, 1.0);
                    current.is_muted = current.volume == 0.0;
                }
            }
            CastControlCommand::ToggleMute => {
                current.is_muted = req.is_muted.unwrap_or(!current.is_muted);
            }
            CastControlCommand::Stop => current.playback_state = "Stopped".to_string(),
        }

        current.updated_epoch_secs = now_epoch_secs();
        let snapshot = current.clone();
        if req.command == CastControlCommand::Stop {
            sessions.remove(&id);
        }
        snapshot
    };

    // If DLNA target exposes control_url, dispatch matching SOAP command
    if updated.protocol == "dlna" {
        if let Some(target) = state.cast_discovery.get_target(&updated.target_id).await {
            if let Some(ref control_url) = target.control_url {
                let (action_name, soap_xml) = match req.command {
                    CastControlCommand::Play => ("Play", build_dlna_soap_action("Play", None)),
                    CastControlCommand::Pause => ("Pause", build_dlna_soap_action("Pause", None)),
                    CastControlCommand::TogglePlayPause => {
                        if updated.playback_state == "Playing" {
                            ("Play", build_dlna_soap_action("Play", None))
                        } else {
                            ("Pause", build_dlna_soap_action("Pause", None))
                        }
                    }
                    CastControlCommand::Seek => (
                        "Seek",
                        build_dlna_soap_action(
                            "Seek",
                            Some(&format_dlna_duration_hms(updated.position_secs)),
                        ),
                    ),
                    CastControlCommand::Stop => ("Stop", build_dlna_soap_action("Stop", None)),
                    CastControlCommand::SetVolume | CastControlCommand::ToggleMute => {
                        ("", String::new())
                    }
                };
                if !action_name.is_empty() {
                    let _ = dispatch_dlna_soap_command(control_url, action_name, &soap_xml).await;
                }
            }
        }
    }

    // Keep watch history aligned with remote playback position
    let profile_id = session.claims.profile_id.as_deref().unwrap_or("default");
    let now_ts = format!("{}", updated.updated_epoch_secs);
    let wp = state.watch_history.update_progress(
        profile_id,
        &updated.media_id,
        updated.position_secs as u32,
        updated.duration_secs as u32,
        Some(&updated.target_id),
        None,
        None,
        false,
        &now_ts,
    );
    // Broadcast real-time update to all WebSocket subscribers first
    state
        .ws_hub
        .publish(WsEvent::cast_session_state(updated.clone()));
    state.persist_watch_progress(&wp).await;

    Ok(Json(updated))
}

/// Terminates an active remote Cast session and broadcasts a `"Stopped"` event.
async fn stop_cast_session(
    session: AuthenticatedSession,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<CastSessionStatePayload>, ApiErrorResponse> {
    control_cast_session(
        session,
        State(state),
        Path(id),
        Json(CastControlRequest {
            command: CastControlCommand::Stop,
            position_secs: None,
            volume: None,
            is_muted: None,
        }),
    )
    .await
}
