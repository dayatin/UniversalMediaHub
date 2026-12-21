//! Expiring Password-Protected Share Links & Public `/s/{token}` Endpoints (`Subphase 5.1.2`).
//!
//! Provides:
//! - Authenticated Share Links CRUD: `GET /api/v1/shares`, `POST /api/v1/shares`, `DELETE /api/v1/shares/{share_id}`
//! - Global admin share toggle: `GET|PUT /api/v1/admin/shares/settings`
//! - Public unauthenticated recipient APIs: `GET /api/v1/public/shares/{token}`,
//!   `POST /api/v1/public/shares/{token}/unlock`, `GET /api/v1/public/shares/{token}/download`
//!   (plus `/s/{token}/download` alias) enforcing `410 Gone`, Argon2id password checks,
//!   failure rate-limiting, download caps, strict single-file/folder containment, and BLAKE3 audit logging.

#![forbid(unsafe_code)]

use std::{
    collections::HashSet,
    path::{Path as FsPath, PathBuf},
    sync::atomic::Ordering,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use futures_util::stream;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tracing::{info, warn};
use umh_crypto::audit::{AuditActor, AuditClientContext, AuditEventType, AuditOutcome};
use umh_identity::{hash_password, verify_password, AccountRole};
use umh_storage::{
    clean_canonicalize, guess_mime_type, paths_match_prefix, PersistedShareLink,
    ShareLinksRepository, StorageRootDescriptor, StorageRootId, StorageRootStatus, StorageSandbox,
    VfsPath,
};

use crate::{
    middleware::{
        acl::require_root_read,
        auth::{AuthenticatedSession, RequireAdmin},
        error::ApiErrorResponse,
        rate_limit::{rate_limited_response, ClientIp, RATE_LIMIT_WINDOW},
    },
    routes::{admin::record_admin_audit_persisted, zip_stream},
    state::AppState,
};

const SHARE_UNLOCK_TTL_SECS: u64 = 15 * 60;
const SHARE_PASSWORD_FAILURE_MAX_PER_MIN: usize = 5;

/// Target kind of a shared link (`"file"` or `"folder"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShareEntryKind {
    /// A single regular file.
    File,
    /// A directory subtree beneath an enrolled root.
    Folder,
}

impl ShareEntryKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Folder => "folder",
        }
    }

    pub(crate) fn parse_str(raw: &str) -> Self {
        match raw {
            "folder" => Self::Folder,
            _ => Self::File,
        }
    }
}

/// Lifecycle state of a share link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareLinkStatus {
    /// Link is active and redeemable.
    Active,
    /// Link reached its expiration timestamp.
    Expired,
    /// Link reached its maximum download quota.
    Exhausted,
    /// Link was explicitly revoked by its owner or an administrator.
    Revoked,
}

/// In-memory & hydrated share link state stored in `AppState::share_links`.
#[derive(Debug, Clone)]
pub struct ShareLinkRecord {
    /// Unique share ID (`shr_<hex>`).
    pub share_id: String,
    /// High-entropy share URL token (`umhs_<hex>`).
    pub token: String,
    /// Owning storage root ID.
    pub root_id: String,
    /// Confined virtual path beneath `root_id`.
    pub vfs_path: String,
    /// Shared target kind (`file` or `folder`).
    pub entry_kind: ShareEntryKind,
    /// Leaf filename/folder name shown to recipient.
    pub target_name: String,
    /// Optional creator label.
    pub label: Option<String>,
    /// Creator account ID.
    pub created_by_account_id: String,
    /// Optional Argon2id PHC hash protecting access.
    pub password_hash: Option<String>,
    /// Optional maximum download count before `410 Gone`.
    pub max_downloads: Option<u64>,
    /// Current recorded download count.
    pub download_count: u64,
    /// Creation timestamp (Unix epoch seconds).
    pub created_at_epoch_secs: u64,
    /// Optional expiration timestamp (Unix epoch seconds).
    pub expires_at_epoch_secs: Option<u64>,
    /// Optional revocation timestamp (Unix epoch seconds).
    pub revoked_at_epoch_secs: Option<u64>,
}

impl ShareLinkRecord {
    /// Computes effective lifecycle status at `now`.
    #[must_use]
    pub fn effective_status(&self, now: u64) -> ShareLinkStatus {
        if self.revoked_at_epoch_secs.is_some() {
            return ShareLinkStatus::Revoked;
        }
        if self.expires_at_epoch_secs.is_some_and(|exp| now >= exp) {
            return ShareLinkStatus::Expired;
        }
        if self
            .max_downloads
            .is_some_and(|max| self.download_count >= max)
        {
            return ShareLinkStatus::Exhausted;
        }
        ShareLinkStatus::Active
    }

    /// Converts to sanitized API view (never exposes `password_hash`).
    #[must_use]
    pub fn to_view(&self, now: u64) -> ShareLinkView {
        let status = self.effective_status(now);
        ShareLinkView {
            share_id: self.share_id.clone(),
            token: self.token.clone(),
            share_url: format!("/s/{}", self.token),
            root_id: self.root_id.clone(),
            vfs_path: self.vfs_path.clone(),
            entry_kind: self.entry_kind,
            target_name: self.target_name.clone(),
            label: self.label.clone(),
            created_by_account_id: self.created_by_account_id.clone(),
            has_password: self.password_hash.is_some(),
            max_downloads: self.max_downloads,
            download_count: self.download_count,
            remaining_downloads: self
                .max_downloads
                .map(|m| m.saturating_sub(self.download_count)),
            created_at_epoch_secs: self.created_at_epoch_secs,
            expires_at_epoch_secs: self.expires_at_epoch_secs,
            revoked_at_epoch_secs: self.revoked_at_epoch_secs,
            status,
        }
    }

    pub(crate) fn from_persisted(p: PersistedShareLink) -> Self {
        Self {
            share_id: p.share_id,
            token: p.token,
            root_id: p.root_id,
            vfs_path: p.vfs_path,
            entry_kind: ShareEntryKind::parse_str(&p.entry_kind),
            target_name: p.target_name,
            label: p.label,
            created_by_account_id: p.created_by_account_id,
            password_hash: p.password_hash,
            max_downloads: p.max_downloads.and_then(|v| u64::try_from(v).ok()),
            download_count: u64::try_from(p.download_count.max(0)).unwrap_or(0),
            created_at_epoch_secs: u64::try_from(p.created_at_epoch_secs.max(0)).unwrap_or(0),
            expires_at_epoch_secs: p
                .expires_at_epoch_secs
                .and_then(|v| u64::try_from(v.max(0)).ok()),
            revoked_at_epoch_secs: p
                .revoked_at_epoch_secs
                .and_then(|v| u64::try_from(v.max(0)).ok()),
        }
    }
}

/// Sanitized authenticated share link view (`password_hash` omitted).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareLinkView {
    /// Share ID.
    pub share_id: String,
    /// Opaque public token.
    pub token: String,
    /// Relative share landing URL (`/s/{token}`).
    pub share_url: String,
    /// Enrolled root ID.
    pub root_id: String,
    /// Confined virtual path.
    pub vfs_path: String,
    /// `"file"` or `"folder"`.
    pub entry_kind: ShareEntryKind,
    /// Leaf filename/folder name.
    pub target_name: String,
    /// Optional label.
    pub label: Option<String>,
    /// Account ID of creator.
    pub created_by_account_id: String,
    /// Whether access requires a password.
    pub has_password: bool,
    /// Optional maximum download count.
    pub max_downloads: Option<u64>,
    /// Current download count.
    pub download_count: u64,
    /// Remaining downloads if capped.
    pub remaining_downloads: Option<u64>,
    /// Creation timestamp (epoch seconds).
    pub created_at_epoch_secs: u64,
    /// Optional expiry timestamp (epoch seconds).
    pub expires_at_epoch_secs: Option<u64>,
    /// Optional revocation timestamp (epoch seconds).
    pub revoked_at_epoch_secs: Option<u64>,
    /// Effective status (`active`, `expired`, `exhausted`, `revoked`).
    pub status: ShareLinkStatus,
}

/// Request payload for `POST /api/v1/shares`.
#[derive(Debug, Clone, Deserialize)]
pub struct CreateShareLinkRequest {
    /// Target storage root ID.
    pub root_id: String,
    /// Target virtual path inside root (must not be `"/"`).
    pub path: String,
    /// Optional password protecting the link (hashed with Argon2id).
    pub password: Option<String>,
    /// Optional expiration duration in hours (`None` = inherits `expires_at_epoch_secs` or never).
    pub expires_in_hours: Option<u64>,
    /// Explicit Unix epoch timestamp in seconds when the link expires.
    pub expires_at_epoch_secs: Option<u64>,
    /// Optional maximum download count (`>= 1`).
    pub max_downloads: Option<u64>,
    /// Optional descriptive label for creator tracking.
    pub label: Option<String>,
}

/// Optional filters on `GET /api/v1/shares`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ListSharesQuery {
    /// Filter by storage root ID.
    pub root_id: Option<String>,
    /// Filter by exact virtual path.
    pub path: Option<String>,
}

/// Admin global share settings view & update request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareSettingsPayload {
    /// Global master toggle allowing/blocking all public share endpoints.
    pub public_shares_enabled: bool,
}

/// Recipient unlock request for `POST /api/v1/public/shares/{token}/unlock`.
#[derive(Debug, Clone, Deserialize)]
pub struct UnlockShareRequest {
    /// Recipient-entered password.
    pub password: String,
}

/// Query parameters accepted on public share info & download endpoints.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct PublicShareQuery {
    /// Signed unlock ticket returned by `/unlock`.
    pub unlock: Option<String>,
    /// Relative sub-path strictly inside a shared folder (rejected for single-file shares).
    pub path: Option<String>,
    /// When `true`, sets `Content-Disposition: inline` on file downloads.
    #[serde(default)]
    pub inline: Option<bool>,
}

/// Folder child metadata returned ONLY for unlocked folder shares.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicSharedChildEntry {
    /// Child filename.
    pub name: String,
    /// Relative path inside the shared folder (`/sub/file.txt` — never exposes host or root path).
    pub relative_path: String,
    /// Entry kind (`"file"` or `"directory"`).
    pub file_type: String,
    /// Size in bytes (for files).
    pub size_bytes: u64,
    /// MIME guess.
    pub mime_type: Option<String>,
}

/// Sanitized public metadata response for `GET /api/v1/public/shares/{token}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicShareInfoResponse {
    /// Target file or folder display name (leaf only — root & parent names omitted).
    pub target_name: String,
    /// Target kind (`file` or `folder`).
    pub entry_kind: ShareEntryKind,
    /// Optional creator label.
    pub label: Option<String>,
    /// File size in bytes (or total top-level bytes if unlocked folder).
    pub size_bytes: Option<u64>,
    /// MIME type guess (for single-file shares).
    pub mime_type: Option<String>,
    /// Whether this share requires password verification.
    pub requires_password: bool,
    /// Whether caller has unlocked the share (always `true` if no password is set).
    pub unlocked: bool,
    /// Optional expiration epoch timestamp.
    pub expires_at_epoch_secs: Option<u64>,
    /// Optional remaining download count.
    pub remaining_downloads: Option<u64>,
    /// Folder entries strictly beneath shared folder (present only when `entry_kind == folder` & `unlocked`).
    pub entries: Vec<PublicSharedChildEntry>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn generate_random_hex(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len];
    rand::thread_rng().fill_bytes(&mut buf);
    hex::encode(buf)
}

fn sign_unlock_ticket(secret: &[u8; 32], share_id: &str, expires_at: u64) -> String {
    let msg = format!("umh:share:unlock:{share_id}:{expires_at}");
    let mac = blake3::keyed_hash(secret, msg.as_bytes());
    format!("{share_id}.{expires_at}.{}", hex::encode(mac.as_bytes()))
}

fn verify_unlock_ticket(secret: &[u8; 32], share_id: &str, ticket: &str, now: u64) -> bool {
    let mut parts = ticket.split('.');
    let Some(t_share_id) = parts.next() else {
        return false;
    };
    let Some(exp_str) = parts.next() else {
        return false;
    };
    let Some(sig_hex) = parts.next() else {
        return false;
    };
    if parts.next().is_some() || t_share_id != share_id {
        return false;
    }
    let Ok(exp) = exp_str.parse::<u64>() else {
        return false;
    };
    if now >= exp {
        return false;
    }
    let Ok(provided_bytes) = hex::decode(sig_hex) else {
        return false;
    };
    let msg = format!("umh:share:unlock:{share_id}:{exp}");
    let expected = blake3::keyed_hash(secret, msg.as_bytes());
    provided_bytes.len() == 32 && expected.as_bytes() == provided_bytes.as_slice()
}

fn extract_unlock_ticket(headers: &HeaderMap, query: &PublicShareQuery) -> Option<String> {
    if let Some(h) = headers.get("x-share-unlock").and_then(|v| v.to_str().ok()) {
        let trimmed = h.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    query
        .unlock
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn resolve_share_sandbox(
    state: &AppState,
    root_id: &str,
) -> Result<StorageSandbox, ApiErrorResponse> {
    let root = state.storage_manager.get_root(root_id).ok_or_else(|| {
        ApiErrorResponse::not_found("Shared resource storage root is unavailable")
    })?;
    if root.status == StorageRootStatus::Offline {
        return Err(ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ROOT_OFFLINE",
            "Shared resource storage volume is currently offline",
        ));
    }
    let descriptor = StorageRootDescriptor {
        id: StorageRootId::new(&root.root_id).map_err(ApiErrorResponse::from)?,
        name: root.name,
        canonical_host_path: root.canonical_host_path,
        storage_class: root.storage_class,
        access_mode: root.access_mode,
        status: root.status,
        quota_bytes: root.quota_bytes,
        used_bytes: root.used_bytes,
        available_bytes: root.available_bytes,
        created_at_epoch_secs: root.created_at,
        last_health_check_epoch_secs: root.updated_at,
    };
    StorageSandbox::new(descriptor).map_err(ApiErrorResponse::from)
}

async fn record_public_share_audit(
    state: &AppState,
    client_ip: &str,
    event_type: AuditEventType,
    share_id: &str,
    outcome: AuditOutcome,
    details_json: &str,
) {
    let now = now_ms();
    let client_ctx = AuditClientContext {
        client_ip: client_ip.to_string(),
        device_fingerprint: None,
        connection_tier: "PublicShare".to_string(),
    };
    let rec = {
        let mut lock = state
            .audit_chain
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        lock.append(
            now,
            AuditActor::Anonymous,
            event_type,
            format!("urn:umh:share:{share_id}"),
            client_ctx,
            outcome,
            details_json,
        )
    };
    state.persist_audit_record(&rec).await;
}

fn ensure_share_active_or_error(
    state: &AppState,
    token: &str,
    now: u64,
) -> Result<ShareLinkRecord, ApiErrorResponse> {
    if !state.public_shares_enabled.load(Ordering::Relaxed) {
        return Err(ApiErrorResponse::forbidden(
            "PUBLIC_SHARES_DISABLED",
            "Public share links are globally disabled by the administrator",
        ));
    }

    let rec = {
        let guard = state
            .share_links
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        guard.get(token).cloned()
    }
    .ok_or_else(|| ApiErrorResponse::not_found("Share link not found"))?;

    match rec.effective_status(now) {
        ShareLinkStatus::Active => Ok(rec),
        ShareLinkStatus::Revoked => Err(ApiErrorResponse::new(
            StatusCode::GONE,
            "SHARE_REVOKED",
            "This share link has been revoked",
        )),
        ShareLinkStatus::Expired => Err(ApiErrorResponse::new(
            StatusCode::GONE,
            "SHARE_EXPIRED",
            "This share link has expired",
        )),
        ShareLinkStatus::Exhausted => Err(ApiErrorResponse::new(
            StatusCode::GONE,
            "SHARE_DOWNLOAD_LIMIT_REACHED",
            "This share link has reached its maximum download limit",
        )),
    }
}

/// Lists share links owned by caller (or all links if Admin/SuperAdmin): `GET /api/v1/shares`.
pub async fn list_share_links(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(query): Query<ListSharesQuery>,
) -> Result<Json<Vec<ShareLinkView>>, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot manage share links",
        ));
    }
    let now = now_secs();
    let is_admin = session.is_admin();
    let guard = state
        .share_links
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let mut items: Vec<ShareLinkView> = guard
        .values()
        .filter(|r| is_admin || r.created_by_account_id == session.account_id())
        .filter(|r| query.root_id.as_ref().is_none_or(|rid| &r.root_id == rid))
        .filter(|r| query.path.as_ref().is_none_or(|p| &r.vfs_path == p))
        .map(|r| r.to_view(now))
        .collect();
    items.sort_by_key(|v| std::cmp::Reverse(v.created_at_epoch_secs));
    Ok(Json(items))
}

/// Creates a new expiring / password-protected / capped share link: `POST /api/v1/shares`.
pub async fn create_share_link(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<CreateShareLinkRequest>,
) -> Result<(StatusCode, Json<ShareLinkView>), ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot create share links",
        ));
    }
    if !state.public_shares_enabled.load(Ordering::Relaxed) && !session.is_admin() {
        return Err(ApiErrorResponse::forbidden(
            "PUBLIC_SHARES_DISABLED",
            "Public share creation is disabled by administrator policy",
        ));
    }

    require_root_read(&state, session.account_id(), session.role(), &req.root_id)?;
    let sandbox = resolve_share_sandbox(&state, &req.root_id)?;
    let vfs_path = VfsPath::new(&req.path).map_err(ApiErrorResponse::from)?;
    if vfs_path.as_str() == "/" {
        return Err(ApiErrorResponse::bad_request(
            "Cannot share the entire storage root; select a specific file or subfolder",
        ));
    }

    let resolved_host = sandbox
        .resolve_vfs_path(&vfs_path)
        .map_err(ApiErrorResponse::from)?;
    let meta = tokio::fs::metadata(&resolved_host)
        .await
        .map_err(|_| ApiErrorResponse::not_found("Target file or folder does not exist"))?;

    let entry_kind = if meta.is_dir() {
        ShareEntryKind::Folder
    } else if meta.is_file() {
        ShareEntryKind::File
    } else {
        return Err(ApiErrorResponse::bad_request(
            "Shared target must be a regular file or directory",
        ));
    };

    if matches!(req.max_downloads, Some(0)) {
        return Err(ApiErrorResponse::bad_request(
            "max_downloads must be at least 1 when specified",
        ));
    }

    let now = now_secs();
    let expires_at_epoch_secs = if let Some(hours) = req.expires_in_hours {
        if hours == 0 {
            return Err(ApiErrorResponse::bad_request(
                "expires_in_hours must be at least 1",
            ));
        }
        Some(now.saturating_add(hours.saturating_mul(3600)))
    } else {
        req.expires_at_epoch_secs
    };

    let raw_password = req
        .password
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let password_hash = if let Some(pw) = raw_password {
        if pw.len() < 4 {
            return Err(ApiErrorResponse::bad_request(
                "Share password must be at least 4 characters",
            ));
        }
        let hashed = tokio::task::spawn_blocking(move || hash_password(&pw))
            .await
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
            .map_err(|e| ApiErrorResponse::internal_error(format!("Password hash failure: {e}")))?;
        Some(hashed)
    } else {
        None
    };

    let share_id = format!("shr_{}", generate_random_hex(10));
    let token = format!("umhs_{}", generate_random_hex(16));
    let target_name = vfs_path
        .file_name()
        .filter(|s| !s.is_empty())
        .unwrap_or("shared-item")
        .to_string();
    let label = req
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(120).collect());

    let record = ShareLinkRecord {
        share_id: share_id.clone(),
        token: token.clone(),
        root_id: req.root_id,
        vfs_path: vfs_path.as_str().to_string(),
        entry_kind,
        target_name,
        label,
        created_by_account_id: session.account_id().to_string(),
        password_hash,
        max_downloads: req.max_downloads,
        download_count: 0,
        created_at_epoch_secs: now,
        expires_at_epoch_secs,
        revoked_at_epoch_secs: None,
    };

    if let Some(ref db) = state.db {
        let repo = ShareLinksRepository::new(db.as_ref().clone());
        let row = PersistedShareLink {
            share_id: record.share_id.clone(),
            token: record.token.clone(),
            root_id: record.root_id.clone(),
            vfs_path: record.vfs_path.clone(),
            entry_kind: record.entry_kind.as_str().to_string(),
            target_name: record.target_name.clone(),
            label: record.label.clone(),
            created_by_account_id: record.created_by_account_id.clone(),
            password_hash: record.password_hash.clone(),
            max_downloads: record.max_downloads.map(|v| v as i64),
            download_count: 0,
            created_at_epoch_secs: record.created_at_epoch_secs as i64,
            expires_at_epoch_secs: record.expires_at_epoch_secs.map(|v| v as i64),
            revoked_at_epoch_secs: None,
        };
        if let Err(e) = repo.create(&row).await {
            warn!(error = %e, "Failed persisting share link to SQLite");
        }
    }

    {
        let mut guard = state
            .share_links
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        guard.insert(token, record.clone());
    }

    record_admin_audit_persisted(
        &state,
        &session,
        AuditEventType::ShareTokenCreated,
        &format!("urn:umh:share:{share_id}"),
        AuditOutcome::Success,
        &json!({
            "root_id": record.root_id,
            "path": record.vfs_path,
            "entry_kind": record.entry_kind.as_str(),
            "has_password": record.password_hash.is_some(),
            "max_downloads": record.max_downloads,
        })
        .to_string(),
    )
    .await;

    info!(share_id = %share_id, path = %record.vfs_path, "Share link created");
    Ok((StatusCode::CREATED, Json(record.to_view(now))))
}

/// Immediately revokes an existing share link (`410 Gone` on future accesses): `DELETE /api/v1/shares/{share_id}`.
pub async fn revoke_share_link(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(share_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot revoke share links",
        ));
    }

    let now = now_secs();
    let updated_view = {
        let mut guard = state
            .share_links
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        let target = guard
            .values_mut()
            .find(|r| r.share_id == share_id)
            .ok_or_else(|| ApiErrorResponse::not_found("Share link not found"))?;
        if !session.is_admin() && target.created_by_account_id != session.account_id() {
            return Err(ApiErrorResponse::forbidden(
                "INSUFFICIENT_PERMISSIONS",
                "Only the share creator or an administrator can revoke this link",
            ));
        }
        if target.revoked_at_epoch_secs.is_none() {
            target.revoked_at_epoch_secs = Some(now);
        }
        target.to_view(now)
    };

    if let Some(ref db) = state.db {
        let repo = ShareLinksRepository::new(db.as_ref().clone());
        let _ = repo.revoke(&share_id, now as i64).await;
    }

    record_admin_audit_persisted(
        &state,
        &session,
        AuditEventType::ShareTokenRevoked,
        &format!("urn:umh:share:{share_id}"),
        AuditOutcome::Success,
        &json!({ "revoked_at": now }).to_string(),
    )
    .await;

    Ok(Json(json!({
        "revoked": true,
        "share": updated_view,
    })))
}

/// Returns global share policy toggle (`GET /api/v1/admin/shares/settings`).
pub async fn get_share_settings(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Json<ShareSettingsPayload> {
    Json(ShareSettingsPayload {
        public_shares_enabled: state.public_shares_enabled.load(Ordering::Relaxed),
    })
}

/// Updates global share policy toggle (`PUT /api/v1/admin/shares/settings`).
pub async fn update_share_settings(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Json(payload): Json<ShareSettingsPayload>,
) -> Json<ShareSettingsPayload> {
    state
        .public_shares_enabled
        .store(payload.public_shares_enabled, Ordering::Relaxed);
    let now = now_secs();
    if let Some(ref db) = state.db {
        let repo = ShareLinksRepository::new(db.as_ref().clone());
        let _ = repo
            .set_public_shares_enabled(payload.public_shares_enabled, now as i64)
            .await;
    }
    record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::StorageRootModified,
        "urn:umh:shares:global_settings",
        AuditOutcome::Success,
        &json!({ "public_shares_enabled": payload.public_shares_enabled }).to_string(),
    )
    .await;
    Json(payload)
}

fn collect_shared_folder_children(
    folder_host_path: &FsPath,
) -> Result<Vec<PublicSharedChildEntry>, ApiErrorResponse> {
    let canon_folder = clean_canonicalize(folder_host_path)
        .map_err(|e| ApiErrorResponse::internal_error(format!("Invalid shared folder: {e}")))?;
    let mut entries = Vec::new();
    let Ok(rd) = std::fs::read_dir(&canon_folder) else {
        return Ok(entries);
    };
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if name.starts_with(".umh-") {
            continue;
        }
        let path = item.path();
        let Ok(canon_item) = clean_canonicalize(&path) else {
            continue;
        };
        // Reject symlinks escaping the shared folder
        if !paths_match_prefix(&canon_item, &canon_folder) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&canon_item) else {
            continue;
        };
        if meta.is_dir() {
            entries.push(PublicSharedChildEntry {
                relative_path: format!("/{name}"),
                name,
                file_type: "directory".to_string(),
                size_bytes: 0,
                mime_type: None,
            });
        } else if meta.is_file() {
            let mime = guess_mime_type(&name);
            entries.push(PublicSharedChildEntry {
                relative_path: format!("/{name}"),
                name,
                file_type: "file".to_string(),
                size_bytes: meta.len(),
                mime_type: mime,
            });
        }
    }
    entries.sort_by(|a, b| {
        b.file_type
            .cmp(&a.file_type)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

fn collect_recursive_zip_entries_within_folder(
    base_folder: &FsPath,
    rel_sub: Option<&str>,
) -> Result<Vec<(PathBuf, String)>, ApiErrorResponse> {
    let canon_base = clean_canonicalize(base_folder)
        .map_err(|_| ApiErrorResponse::not_found("Shared folder is unavailable"))?;

    let start_dir = if let Some(sub) = rel_sub
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "/")
    {
        let sub_vfs = VfsPath::new(sub).map_err(|_| {
            ApiErrorResponse::forbidden(
                "SHARE_CONTAINMENT_VIOLATION",
                "Requested path attempts to escape shared folder",
            )
        })?;
        let candidate = sub_vfs
            .as_str()
            .trim_start_matches('/')
            .split('/')
            .fold(canon_base.clone(), |acc, seg| acc.join(seg));
        let canon = clean_canonicalize(&candidate)
            .map_err(|_| ApiErrorResponse::not_found("Shared subfolder not found"))?;
        if !paths_match_prefix(&canon, &canon_base) {
            return Err(ApiErrorResponse::forbidden(
                "SHARE_CONTAINMENT_VIOLATION",
                "Requested path escapes shared folder boundary",
            ));
        }
        canon
    } else {
        canon_base.clone()
    };

    let mut files = Vec::new();
    let mut stack = vec![start_dir.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(".umh-") {
                continue;
            }
            let Ok(canon_entry) = clean_canonicalize(&entry.path()) else {
                continue;
            };
            if !paths_match_prefix(&canon_entry, &canon_base) {
                continue;
            }
            if canon_entry.is_dir() {
                stack.push(canon_entry);
            } else if canon_entry.is_file() {
                let rel = canon_entry
                    .strip_prefix(&start_dir)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or(name);
                files.push((canon_entry, rel));
            }
        }
    }
    Ok(files)
}

/// Public sanitized share metadata endpoint: `GET /api/v1/public/shares/{token}`.
pub async fn get_public_share_info(
    State(state): State<AppState>,
    Path(token): Path<String>,
    headers: HeaderMap,
    Query(query): Query<PublicShareQuery>,
) -> Result<Json<PublicShareInfoResponse>, ApiErrorResponse> {
    let now = now_secs();
    let rec = ensure_share_active_or_error(&state, &token, now)?;
    let requires_password = rec.password_hash.is_some();
    let unlocked = if requires_password {
        extract_unlock_ticket(&headers, &query).is_some_and(|t| {
            verify_unlock_ticket(&state.share_ticket_secret, &rec.share_id, &t, now)
        })
    } else {
        true
    };

    let sandbox = resolve_share_sandbox(&state, &rec.root_id)?;
    let vfs_path = VfsPath::new(&rec.vfs_path).map_err(ApiErrorResponse::from)?;
    let host_target = sandbox
        .resolve_vfs_path(&vfs_path)
        .map_err(ApiErrorResponse::from)?;

    let (size_bytes, mime_type, entries) = if rec.entry_kind == ShareEntryKind::File {
        let meta = tokio::fs::metadata(&host_target)
            .await
            .map_err(|_| ApiErrorResponse::not_found("Shared file is no longer present"))?;
        (
            Some(meta.len()),
            guess_mime_type(&rec.target_name),
            Vec::new(),
        )
    } else if unlocked {
        let sub_entries = if let Some(ref sub) = query.path {
            let sub_clean = sub.trim();
            if sub_clean.is_empty() || sub_clean == "/" {
                collect_shared_folder_children(&host_target)?
            } else {
                let sub_vfs = VfsPath::new(sub_clean).map_err(|_| {
                    ApiErrorResponse::forbidden(
                        "SHARE_CONTAINMENT_VIOLATION",
                        "Sub-path escapes shared folder boundary",
                    )
                })?;
                let canon_base = clean_canonicalize(&host_target)
                    .map_err(|_| ApiErrorResponse::not_found("Shared folder not found"))?;
                let candidate = sub_vfs
                    .as_str()
                    .trim_start_matches('/')
                    .split('/')
                    .fold(canon_base.clone(), |acc, seg| acc.join(seg));
                let canon_sub = clean_canonicalize(&candidate)
                    .map_err(|_| ApiErrorResponse::not_found("Shared subfolder not found"))?;
                if !paths_match_prefix(&canon_sub, &canon_base) {
                    return Err(ApiErrorResponse::forbidden(
                        "SHARE_CONTAINMENT_VIOLATION",
                        "Sub-path escapes shared folder boundary",
                    ));
                }
                let mut children = collect_shared_folder_children(&canon_sub)?;
                let prefix = sub_vfs.as_str().trim_end_matches('/');
                for c in &mut children {
                    c.relative_path = format!("{prefix}{}", c.relative_path);
                }
                children
            }
        } else {
            collect_shared_folder_children(&host_target)?
        };
        (None, None, sub_entries)
    } else {
        (None, None, Vec::new())
    };

    Ok(Json(PublicShareInfoResponse {
        target_name: rec.target_name,
        entry_kind: rec.entry_kind,
        label: rec.label,
        size_bytes,
        mime_type,
        requires_password,
        unlocked,
        expires_at_epoch_secs: rec.expires_at_epoch_secs,
        remaining_downloads: rec
            .max_downloads
            .map(|m| m.saturating_sub(rec.download_count)),
        entries,
    }))
}

/// Verifies password on a protected share link with strict failure rate-limiting: `POST /api/v1/public/shares/{token}/unlock`.
pub async fn unlock_public_share(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Path(token): Path<String>,
    Json(req): Json<UnlockShareRequest>,
) -> Result<Response, ApiErrorResponse> {
    let now = now_secs();
    let rec = ensure_share_active_or_error(&state, &token, now)?;
    let rate_key = format!("share_pw:{}:{}", rec.share_id, client_ip);

    if let Err(retry_after) = state.rate_limiter.check(
        &rate_key,
        SHARE_PASSWORD_FAILURE_MAX_PER_MIN,
        RATE_LIMIT_WINDOW,
    ) {
        record_public_share_audit(
            &state,
            &client_ip,
            AuditEventType::AuthRateLimited,
            &rec.share_id,
            AuditOutcome::Denied {
                reason: "Share password failure rate limit exceeded".to_string(),
            },
            &json!({ "retry_after_secs": retry_after }).to_string(),
        )
        .await;
        return Ok(rate_limited_response(
            retry_after,
            "Too many incorrect share password attempts. Try again later.",
        ));
    }

    let Some(stored_hash) = rec.password_hash else {
        let expires_at = now.saturating_add(SHARE_UNLOCK_TTL_SECS);
        let ticket = sign_unlock_ticket(&state.share_ticket_secret, &rec.share_id, expires_at);
        return Ok(Json(json!({
            "unlocked": true,
            "unlock_ticket": ticket,
            "expires_at_epoch_secs": expires_at,
        }))
        .into_response());
    };

    let pw = req.password;
    let valid = tokio::task::spawn_blocking(move || verify_password(&pw, &stored_hash))
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .map_err(|e| ApiErrorResponse::internal_error(format!("Verification failed: {e}")))?;

    if !valid {
        state.rate_limiter.record(&rate_key, RATE_LIMIT_WINDOW);
        record_public_share_audit(
            &state,
            &client_ip,
            AuditEventType::ShareTokenAccessed,
            &rec.share_id,
            AuditOutcome::Denied {
                reason: "Incorrect share password".to_string(),
            },
            "{}",
        )
        .await;
        return Err(ApiErrorResponse::unauthorized(
            "INVALID_SHARE_PASSWORD",
            "Incorrect share password",
        ));
    }

    let expires_at = now.saturating_add(SHARE_UNLOCK_TTL_SECS);
    let ticket = sign_unlock_ticket(&state.share_ticket_secret, &rec.share_id, expires_at);
    Ok(Json(json!({
        "unlocked": true,
        "unlock_ticket": ticket,
        "expires_at_epoch_secs": expires_at,
    }))
    .into_response())
}

fn stream_canonical_host_file(
    path: PathBuf,
    range_header: Option<&str>,
    total_size: u64,
    filename: &str,
    mime: &str,
    inline: bool,
) -> Result<Response, ApiErrorResponse> {
    if let Some(range_str) = range_header {
        if let Some(spec) = range_str.strip_prefix("bytes=") {
            let parts: Vec<&str> = spec.split('-').collect();
            if parts.len() == 2 {
                let start: u64 = parts[0].parse().unwrap_or(0);
                let end: u64 = if parts[1].is_empty() {
                    total_size.saturating_sub(1)
                } else {
                    parts[1]
                        .parse()
                        .unwrap_or(total_size.saturating_sub(1))
                        .min(total_size.saturating_sub(1))
                };
                if start <= end && start < total_size {
                    let length = end - start + 1;
                    let body = stream_host_range(path, start, length);
                    return Ok((
                        StatusCode::PARTIAL_CONTENT,
                        [
                            (header::CONTENT_TYPE, mime.to_string()),
                            (header::ACCEPT_RANGES, "bytes".to_string()),
                            (
                                header::CONTENT_RANGE,
                                format!("bytes {start}-{end}/{total_size}"),
                            ),
                            (header::CONTENT_LENGTH, length.to_string()),
                        ],
                        body,
                    )
                        .into_response());
                }
            }
        }
    }

    let disposition = if inline {
        format!("inline; filename=\"{filename}\"")
    } else {
        format!("attachment; filename=\"{filename}\"")
    };
    let body = stream_host_range(path, 0, total_size);
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, mime.to_string()),
            (header::ACCEPT_RANGES, "bytes".to_string()),
            (header::CONTENT_LENGTH, total_size.to_string()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        body,
    )
        .into_response())
}

fn stream_host_range(path: PathBuf, start: u64, length: u64) -> Body {
    const CHUNK: usize = 64 * 1024;
    let byte_stream = stream::try_unfold(
        (None::<tokio::fs::File>, path, start, length),
        |(mut file_opt, path, offset, remaining)| async move {
            if remaining == 0 {
                return Ok::<_, std::io::Error>(None);
            }
            if file_opt.is_none() {
                let mut f = tokio::fs::File::open(&path).await?;
                if offset > 0 {
                    f.seek(std::io::SeekFrom::Start(offset)).await?;
                }
                file_opt = Some(f);
            }
            let Some(f) = file_opt.as_mut() else {
                return Ok(None);
            };
            let to_read = remaining.min(CHUNK as u64) as usize;
            let mut buf = vec![0u8; to_read];
            let n = f.read(&mut buf).await?;
            if n == 0 {
                return Ok(None);
            }
            buf.truncate(n);
            Ok(Some((
                Bytes::from(buf),
                (file_opt, path, offset + n as u64, remaining - n as u64),
            )))
        },
    );
    Body::from_stream(byte_stream)
}

/// Public download & streaming endpoint enforcing containment, expiry, cap, and Argon2 unlock:
/// `GET /api/v1/public/shares/{token}/download` and `GET /s/{token}/download`.
pub async fn download_public_share(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Path(token): Path<String>,
    headers: HeaderMap,
    Query(query): Query<PublicShareQuery>,
) -> Result<Response, ApiErrorResponse> {
    let now = now_secs();
    let rec = ensure_share_active_or_error(&state, &token, now)?;

    if rec.password_hash.is_some() {
        let valid = extract_unlock_ticket(&headers, &query).is_some_and(|t| {
            verify_unlock_ticket(&state.share_ticket_secret, &rec.share_id, &t, now)
        });
        if !valid {
            return Err(ApiErrorResponse::unauthorized(
                "SHARE_PASSWORD_REQUIRED",
                "Password unlock ticket required to access this shared item",
            ));
        }
    }

    let sandbox = resolve_share_sandbox(&state, &rec.root_id)?;
    let root_vfs = VfsPath::new(&rec.vfs_path).map_err(ApiErrorResponse::from)?;
    let canonical_target = sandbox
        .resolve_vfs_path(&root_vfs)
        .map_err(ApiErrorResponse::from)?;
    let canonical_target = clean_canonicalize(&canonical_target)
        .map_err(|_| ApiErrorResponse::not_found("Shared file or folder no longer exists"))?;

    enum DownloadPlan {
        SingleFile {
            host_path: PathBuf,
            filename: String,
            size_bytes: u64,
        },
        FolderZip {
            entries: Vec<(PathBuf, String)>,
            archive_stem: String,
        },
    }

    let plan = if rec.entry_kind == ShareEntryKind::File {
        // Strict containment: single-file share tokens NEVER allow sub-paths or sibling/parent traversal.
        if let Some(ref extra_path) = query.path {
            if !extra_path.trim().is_empty() {
                record_public_share_audit(
                    &state,
                    &client_ip,
                    AuditEventType::ShareTokenAccessed,
                    &rec.share_id,
                    AuditOutcome::Denied {
                        reason: "Path argument rejected on single-file share".to_string(),
                    },
                    &json!({ "attempted_path": extra_path }).to_string(),
                )
                .await;
                return Err(ApiErrorResponse::forbidden(
                    "SHARE_CONTAINMENT_VIOLATION",
                    "Single-file share token cannot traverse directories or access sibling files",
                ));
            }
        }
        let meta = tokio::fs::metadata(&canonical_target)
            .await
            .map_err(|_| ApiErrorResponse::not_found("Shared file not found"))?;
        if !meta.is_file() {
            return Err(ApiErrorResponse::not_found("Shared file not found"));
        }
        DownloadPlan::SingleFile {
            host_path: canonical_target,
            filename: rec.target_name.clone(),
            size_bytes: meta.len(),
        }
    } else if let Some(sub) = query
        .path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "/")
    {
        let sub_vfs = VfsPath::new(sub).map_err(|_| {
            ApiErrorResponse::forbidden(
                "SHARE_CONTAINMENT_VIOLATION",
                "Requested path attempts to escape shared folder",
            )
        })?;
        let candidate = sub_vfs
            .as_str()
            .trim_start_matches('/')
            .split('/')
            .fold(canonical_target.clone(), |acc, seg| acc.join(seg));
        let canon_child = clean_canonicalize(&candidate)
            .map_err(|_| ApiErrorResponse::not_found("Shared item not found"))?;
        if !paths_match_prefix(&canon_child, &canonical_target) {
            return Err(ApiErrorResponse::forbidden(
                "SHARE_CONTAINMENT_VIOLATION",
                "Requested path escapes shared folder boundary",
            ));
        }
        let meta = tokio::fs::metadata(&canon_child)
            .await
            .map_err(|_| ApiErrorResponse::not_found("Shared item not found"))?;
        if meta.is_dir() {
            let entries =
                collect_recursive_zip_entries_within_folder(&canonical_target, Some(sub))?;
            let stem = zip_stream::sanitize_archive_stem(sub_vfs.file_name(), &rec.target_name);
            DownloadPlan::FolderZip {
                entries,
                archive_stem: stem,
            }
        } else {
            let name = sub_vfs.file_name().unwrap_or(&rec.target_name).to_string();
            DownloadPlan::SingleFile {
                host_path: canon_child,
                filename: name,
                size_bytes: meta.len(),
            }
        }
    } else {
        let entries = collect_recursive_zip_entries_within_folder(&canonical_target, None)?;
        let stem = zip_stream::sanitize_archive_stem(Some(&rec.target_name), "shared-folder");
        DownloadPlan::FolderZip {
            entries,
            archive_stem: stem,
        }
    };

    // Atomically reserve and increment download counter before streaming
    {
        let mut guard = state
            .share_links
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        let entry = guard
            .get_mut(&token)
            .ok_or_else(|| ApiErrorResponse::not_found("Share link not found"))?;
        match entry.effective_status(now) {
            ShareLinkStatus::Active => {
                entry.download_count = entry.download_count.saturating_add(1);
            }
            ShareLinkStatus::Exhausted => {
                return Err(ApiErrorResponse::new(
                    StatusCode::GONE,
                    "SHARE_DOWNLOAD_LIMIT_REACHED",
                    "This share link has reached its maximum download limit",
                ));
            }
            ShareLinkStatus::Revoked => {
                return Err(ApiErrorResponse::new(
                    StatusCode::GONE,
                    "SHARE_REVOKED",
                    "This share link has been revoked",
                ));
            }
            ShareLinkStatus::Expired => {
                return Err(ApiErrorResponse::new(
                    StatusCode::GONE,
                    "SHARE_EXPIRED",
                    "This share link has expired",
                ));
            }
        }
    }
    if let Some(ref db) = state.db {
        let repo = ShareLinksRepository::new(db.as_ref().clone());
        let _ = repo.increment_download_count(&rec.share_id).await;
    }

    record_public_share_audit(
        &state,
        &client_ip,
        AuditEventType::ShareTokenAccessed,
        &rec.share_id,
        AuditOutcome::Success,
        &json!({ "entry_kind": rec.entry_kind.as_str() }).to_string(),
    )
    .await;

    let mut _unused_guard_set = HashSet::<String>::new();
    match plan {
        DownloadPlan::SingleFile {
            host_path,
            filename,
            size_bytes,
        } => {
            let mime = guess_mime_type(&filename)
                .unwrap_or_else(|| "application/octet-stream".to_string());
            let range_header = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
            stream_canonical_host_file(
                host_path,
                range_header,
                size_bytes,
                &filename,
                &mime,
                query.inline.unwrap_or(false),
            )
        }
        DownloadPlan::FolderZip {
            entries,
            archive_stem,
        } => Ok(zip_stream::stream_zip_archive(entries, &archive_stem)),
    }
}

/// Standard timeout-guarded Share Links routes mounted under `/api/v1`.
pub fn standard_router() -> Router<AppState> {
    Router::new()
        .route("/shares", get(list_share_links).post(create_share_link))
        .route("/shares/{share_id}", delete(revoke_share_link))
        .route(
            "/admin/shares/settings",
            get(get_share_settings).put(update_share_settings),
        )
        .route("/public/shares/{token}", get(get_public_share_info))
        .route("/public/shares/{token}/unlock", post(unlock_public_share))
}

/// Timeout-exempt streaming download route mounted under `/api/v1`.
pub fn streaming_router() -> Router<AppState> {
    Router::new().route(
        "/public/shares/{token}/download",
        get(download_public_share),
    )
}
