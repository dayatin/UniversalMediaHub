//! Identity and Authentication API route handlers (`FR-IAM-001`..`004`, `FR-IAM-009`, `NFR-SEC-003`).

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use umh_identity::{AccountPublicView, ProfilePublicView};

use crate::{
    middleware::{
        auth::AuthenticatedSession,
        error::ApiErrorResponse,
        rate_limit::{
            enforce_sliding_rate_limit, record_rate_limit_audit, ClientIp, BOOTSTRAP_MAX_PER_MIN,
            LOGIN_FAILURE_MAX_PER_MIN, RATE_LIMIT_WINDOW,
        },
    },
    state::AppState,
};

/// First-run setup bootstrap request payload (`FR-IAM-001`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapRequest {
    /// 256-bit setup bootstrap token.
    pub token: String,
    /// Desired username for initial SuperAdmin.
    pub username: String,
    /// Password for initial SuperAdmin.
    pub password: String,
    /// Optional initial household profile display name.
    #[serde(default)]
    pub profile_name: Option<String>,
}

/// First-run setup bootstrap status response payload (`FR-IAM-001`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapStatusResponse {
    /// True if initial setup bootstrap has not yet been completed.
    pub bootstrap_pending: bool,
}

/// First-run setup bootstrap response payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapResponse {
    /// Newly provisioned SuperAdmin account.
    pub account: AccountPublicView,
    /// Descriptive success message.
    pub message: String,
}

/// Login request payload (`FR-IAM-001`, `FR-IAM-005`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    /// Account username.
    pub username: String,
    /// Account password.
    pub password: String,
    /// Bound device identifier (`FR-IAM-005`). Defaults to generic web client if omitted.
    pub device_id: Option<String>,
}

/// Refresh token request payload (`FR-IAM-009`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshTokenRequest {
    /// Session identifier.
    pub session_id: String,
    /// Secret refresh token.
    pub refresh_token: String,
    /// Device identifier verifying device binding.
    pub device_id: String,
}

/// Logout response payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogoutResponse {
    /// Whether the session was successfully revoked.
    pub revoked: bool,
    /// Confirmation message.
    pub message: String,
}

/// Profile switch request payload (`FR-IAM-002`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwitchProfileRequest {
    /// Target profile ID, or null to clear active profile.
    pub profile_id: Option<String>,
    /// Profile lock PIN if required.
    pub pin: Option<String>,
}

/// Password change request payload (`FR-IAM-003`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePasswordRequest {
    /// Current account password.
    pub current_password: String,
    /// Proposed new account password.
    pub new_password: String,
}

/// Session revocation request payload (`FR-IAM-009`, `NFR-SEC-003`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevokeSessionRequest {
    /// Target session ID to revoke.
    pub session_id: String,
}

/// Authenticated user information response payload (`/api/v1/auth/me`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeResponse {
    /// Authenticated account details.
    pub account: AccountPublicView,
    /// Currently active profile if selected.
    pub active_profile: Option<ProfilePublicView>,
    /// Available household profiles under this account (`FR-IAM-002`).
    pub profiles: Vec<ProfilePublicView>,
    /// Active device identifier.
    pub device_id: String,
    /// Active session identifier.
    pub session_id: String,
}

/// Handler for first-run bootstrap setup: `POST /api/v1/auth/bootstrap` (`FR-IAM-001`).
pub async fn bootstrap(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(payload): Json<BootstrapRequest>,
) -> Result<Response, ApiErrorResponse> {
    let bootstrap_bucket = format!("bootstrap:ip:{client_ip}");
    enforce_sliding_rate_limit(
        &state,
        &bootstrap_bucket,
        BOOTSTRAP_MAX_PER_MIN,
        &client_ip,
        "urn:umh:auth:bootstrap",
        "Too many bootstrap attempts; please retry later",
    )
    .await?;

    // 1. Check if bootstrap is pending and verify token before mutating account state
    if !state.bootstrap_manager.is_pending() {
        return Err(ApiErrorResponse::conflict(
            "BOOTSTRAP_ALREADY_COMPLETED",
            "Initial setup bootstrap has already been completed",
        ));
    }

    state
        .bootstrap_manager
        .verify_token(&payload.token)
        .map_err(ApiErrorResponse::from)?;

    // 2. Validate password strength
    umh_identity::validate_password_strength(&payload.password).map_err(ApiErrorResponse::from)?;

    // 3. Create initial SuperAdmin account using account manager's hasher config
    let account = state
        .account_manager
        .create_account(
            &payload.username,
            &payload.password,
            umh_identity::AccountRole::SuperAdmin,
        )
        .map_err(ApiErrorResponse::from)?;

    // 4. Redeem bootstrap token to mark bootstrap completed
    let _ = state
        .bootstrap_manager
        .redeem(&payload.token, &payload.username, &account.password_hash)
        .map_err(ApiErrorResponse::from)?;

    // 5. Persist initial SuperAdmin account and optional default profile to SQLite
    state.persist_account(&account).await;
    if let Some(ref prof_name) = payload.profile_name {
        let trimmed = prof_name.trim();
        if !trimmed.is_empty() {
            if let Ok(prof) =
                state
                    .account_manager
                    .create_profile(&account.id, trimmed, false, None)
            {
                state.persist_profile(&prof).await;
            }
        }
    }

    // Remove on-disk setup token file so spent tokens cannot mislead subsequent users
    if std::path::Path::new("data/setup_token.txt").exists() {
        let _ = std::fs::remove_file("data/setup_token.txt");
    }

    let response = BootstrapResponse {
        account: account.to_public_view(),
        message: "SuperAdmin account created successfully. Bootstrap endpoint is now disabled."
            .to_string(),
    };

    Ok((StatusCode::CREATED, Json(response)).into_response())
}

/// Handler checking whether initial setup bootstrap is still pending: `GET /api/v1/auth/bootstrap/status`.
pub async fn bootstrap_status(State(state): State<AppState>) -> impl IntoResponse {
    let response = BootstrapStatusResponse {
        bootstrap_pending: state.bootstrap_manager.is_pending(),
    };
    (StatusCode::OK, Json(response))
}

/// Handler for user login: `POST /api/v1/auth/login` (`FR-IAM-001`, `FR-IAM-009`).
pub async fn login(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, ApiErrorResponse> {
    let username_clean = payload.username.trim().to_lowercase();
    let ip_bucket = format!("login:ip:{client_ip}");
    let acct_bucket = format!("login:acct:{username_clean}");

    // Reject before Argon2 hashing if either IP or account has exceeded the failure budget
    let blocked_retry = state
        .rate_limiter
        .check(&ip_bucket, LOGIN_FAILURE_MAX_PER_MIN, RATE_LIMIT_WINDOW)
        .err()
        .or_else(|| {
            state
                .rate_limiter
                .check(&acct_bucket, LOGIN_FAILURE_MAX_PER_MIN, RATE_LIMIT_WINDOW)
                .err()
        });

    if let Some(retry_after) = blocked_retry {
        record_rate_limit_audit(
            &state,
            &client_ip,
            &format!("urn:umh:auth:login:{username_clean}"),
            &format!("{{\"retry_after_secs\":{retry_after}}}"),
        )
        .await;
        return Err(ApiErrorResponse::too_many_requests(
            retry_after,
            "Too many failed login attempts; please wait before trying again",
        ));
    }

    // 1. Authenticate credentials
    let account = match state
        .account_manager
        .authenticate(&payload.username, &payload.password)
    {
        Ok(acc) => {
            state.rate_limiter.clear(&acct_bucket);
            acc
        }
        Err(err) => {
            state.rate_limiter.record(&ip_bucket, RATE_LIMIT_WINDOW);
            if !username_clean.is_empty() {
                state.rate_limiter.record(&acct_bucket, RATE_LIMIT_WINDOW);
            }
            return Err(ApiErrorResponse::from(err));
        }
    };

    // 2. Resolve or fallback device ID
    let device_id = payload
        .device_id
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| format!("dev_web_{}", &state.device_id()[..8]));

    // 3. Issue device-bound dual token pair
    let token_pair = state
        .session_token_manager
        .create_session(&account.id, None, &device_id, account.role)
        .map_err(ApiErrorResponse::from)?;

    state.persist_session(&token_pair.session_id).await;

    Ok((StatusCode::OK, Json(token_pair)).into_response())
}

/// Handler for refresh token rotation: `POST /api/v1/auth/refresh` (`FR-IAM-009`).
pub async fn refresh(
    State(state): State<AppState>,
    Json(payload): Json<RefreshTokenRequest>,
) -> Result<Response, ApiErrorResponse> {
    match state.session_token_manager.refresh_session(
        &payload.session_id,
        &payload.refresh_token,
        &payload.device_id,
    ) {
        Ok(token_pair) => {
            state.persist_session(&token_pair.session_id).await;
            Ok((StatusCode::OK, Json(token_pair)).into_response())
        }
        Err(err) => {
            if matches!(err, umh_identity::IdentityError::RefreshTokenReused) {
                state.persist_session_revocation(&payload.session_id).await;
            }
            Err(ApiErrorResponse::from(err))
        }
    }
}

/// Handler for user logout: `POST /api/v1/auth/logout` (`FR-IAM-009`, `NFR-SEC-003`).
pub async fn logout(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    state
        .session_token_manager
        .revoke_session(session.session_id())
        .map_err(ApiErrorResponse::from)?;

    state.persist_session_revocation(session.session_id()).await;

    let response = LogoutResponse {
        revoked: true,
        message: "Session successfully logged out and revoked".to_string(),
    };

    Ok((StatusCode::OK, Json(response)).into_response())
}

/// Handler for retrieving authenticated user details: `GET /api/v1/auth/me`.
pub async fn me(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let account = state
        .account_manager
        .get_account(session.account_id())
        .ok_or_else(|| ApiErrorResponse::not_found("Authenticated account no longer exists"))?;

    let profiles = state
        .account_manager
        .list_profiles(session.account_id())
        .into_iter()
        .map(|p| p.to_public_view())
        .collect();

    let active_profile = session
        .profile_id()
        .and_then(|pid| state.account_manager.get_profile(pid))
        .map(|p| p.to_public_view());

    let response = MeResponse {
        account: account.to_public_view(),
        active_profile,
        profiles,
        device_id: session.device_id().to_string(),
        session_id: session.session_id().to_string(),
    };

    Ok((StatusCode::OK, Json(response)).into_response())
}

/// Handler for profile switching: `POST /api/v1/auth/profile/switch` (`FR-IAM-002`).
pub async fn switch_profile(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(payload): Json<SwitchProfileRequest>,
) -> Result<Response, ApiErrorResponse> {
    // If a profile ID is specified, verify ownership and PIN
    if let Some(ref prof_id) = payload.profile_id {
        let profile = state
            .account_manager
            .get_profile(prof_id)
            .ok_or_else(|| ApiErrorResponse::not_found("Profile not found"))?;

        if profile.account_id != session.account_id() {
            return Err(ApiErrorResponse::forbidden(
                "FORBIDDEN",
                "Profile does not belong to active account",
            ));
        }

        if profile.has_pin() {
            let pin = payload.pin.as_deref().ok_or_else(|| {
                ApiErrorResponse::unauthorized("PIN_REQUIRED", "Profile requires lock PIN")
            })?;
            let valid_pin = state
                .account_manager
                .verify_profile_pin(prof_id, pin)
                .map_err(ApiErrorResponse::from)?;
            if !valid_pin {
                return Err(ApiErrorResponse::unauthorized(
                    "INVALID_PIN",
                    "Invalid profile lock PIN",
                ));
            }
        }
    }

    let token_pair = state
        .session_token_manager
        .switch_profile(session.session_id(), payload.profile_id)
        .map_err(ApiErrorResponse::from)?;

    state.persist_session(&token_pair.session_id).await;

    Ok((StatusCode::OK, Json(token_pair)).into_response())
}

/// Handler for listing active sessions: `GET /api/v1/auth/sessions` (`FR-IAM-009`).
pub async fn list_sessions(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let sessions = state
        .session_token_manager
        .list_active_sessions_for_account(session.account_id());

    Ok((StatusCode::OK, Json(sessions)).into_response())
}

/// Handler for revoking an active session: `POST /api/v1/auth/sessions/revoke` (`FR-IAM-009`, `NFR-SEC-003`).
pub async fn revoke_session(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(payload): Json<RevokeSessionRequest>,
) -> Result<Response, ApiErrorResponse> {
    // Users can revoke their own sessions; SuperAdmin can revoke any session
    let is_own_session = state
        .session_token_manager
        .list_active_sessions_for_account(session.account_id())
        .iter()
        .any(|s| s.session_id == payload.session_id);

    if !is_own_session && !session.can_manage_hub() {
        return Err(ApiErrorResponse::forbidden(
            "FORBIDDEN",
            "Cannot revoke sessions belonging to other accounts without SuperAdmin privileges",
        ));
    }

    state
        .session_token_manager
        .revoke_session(&payload.session_id)
        .map_err(ApiErrorResponse::from)?;

    state.persist_session_revocation(&payload.session_id).await;

    let response = LogoutResponse {
        revoked: true,
        message: format!("Session '{}' successfully revoked", payload.session_id),
    };

    Ok((StatusCode::OK, Json(response)).into_response())
}

/// Handler for updating password: `POST /api/v1/auth/change-password` (`FR-IAM-003`).
pub async fn change_password(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(payload): Json<ChangePasswordRequest>,
) -> Result<Response, ApiErrorResponse> {
    state
        .account_manager
        .change_password(
            session.account_id(),
            &payload.current_password,
            &payload.new_password,
        )
        .map_err(ApiErrorResponse::from)?;

    if let Some(updated) = state.account_manager.get_account(session.account_id()) {
        state
            .persist_account_password(&updated.id, &updated.password_hash, updated.updated_at)
            .await;
    }

    let response = LogoutResponse {
        revoked: false,
        message: "Password changed successfully".to_string(),
    };

    Ok((StatusCode::OK, Json(response)).into_response())
}

/// Builds and returns the authentication and session sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/bootstrap", post(bootstrap))
        .route("/auth/bootstrap/status", get(bootstrap_status))
        .route("/auth/login", post(login))
        .route("/auth/refresh", post(refresh))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/profile/switch", post(switch_profile))
        .route("/auth/sessions", get(list_sessions))
        .route("/auth/sessions/revoke", post(revoke_session))
        .route("/auth/change-password", post(change_password))
}
