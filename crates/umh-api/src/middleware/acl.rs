//! Granular Per-Root & Per-Library Access Control Engine (`Subphase 1.2.2`, `FR-IAM-008`).

#![forbid(unsafe_code)]

use std::{
    path::Path,
    sync::{Arc, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use umh_identity::AccountRole;
use umh_media::models::{Movie, Series};
use umh_storage::{clean_canonicalize, paths_match_prefix};

use crate::{middleware::error::ApiErrorResponse, state::AppState};

/// Target principal kind for a storage root ACL grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AclPrincipalType {
    /// Specific user account ID (`acc_...`).
    Account,
    /// Global RBAC role (`guest_user`, `standard_user`, `host_admin`, `super_admin`).
    Role,
}

impl AclPrincipalType {
    /// Canonical lowercase database string.
    pub fn as_str(&self) -> &'static str {
        match self {
            AclPrincipalType::Account => "account",
            AclPrincipalType::Role => "role",
        }
    }

    /// Parses canonical principal type strings.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "account" => Some(AclPrincipalType::Account),
            "role" => Some(AclPrincipalType::Role),
            _ => None,
        }
    }
}

/// Access level granted to a principal on a specific storage root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AclPermission {
    /// Access completely denied (`403 Forbidden`).
    None = 0,
    /// Read/browse/download/stream only; mutations rejected with `403`.
    ReadOnly = 1,
    /// Full read and file mutation privileges (still bounded by physical root access mode).
    ReadWrite = 2,
}

impl AclPermission {
    /// Canonical lowercase database string.
    pub fn as_str(&self) -> &'static str {
        match self {
            AclPermission::None => "none",
            AclPermission::ReadOnly => "read_only",
            AclPermission::ReadWrite => "read_write",
        }
    }

    /// Parses canonical permission strings.
    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "none" => Some(AclPermission::None),
            "read_only" => Some(AclPermission::ReadOnly),
            "read_write" => Some(AclPermission::ReadWrite),
            _ => None,
        }
    }

    /// Returns true if the permission grants at least read access.
    pub fn can_read(&self) -> bool {
        !matches!(self, AclPermission::None)
    }

    /// Returns true if the permission grants write access.
    pub fn can_write(&self) -> bool {
        matches!(self, AclPermission::ReadWrite)
    }
}

/// Persisted/runtime ACL grant binding a principal to a storage root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootAclGrant {
    /// Unique grant identifier.
    pub grant_id: String,
    /// Target storage root ID.
    pub root_id: String,
    /// Principal type (`account` or `role`).
    pub principal_type: AclPrincipalType,
    /// Principal account ID or role slug.
    pub principal_id: String,
    /// Assigned permission (`none`, `read_only`, `read_write`).
    pub permission: AclPermission,
    /// Unix epoch seconds created.
    pub created_at: u64,
    /// Unix epoch seconds last modified.
    pub updated_at: u64,
}

/// Thread-safe in-memory store for storage root ACL grants synced with SQLite.
#[derive(Debug, Clone, Default)]
pub struct RootAclStore {
    grants: Arc<RwLock<Vec<RootAclGrant>>>,
}

impl RootAclStore {
    /// Creates an empty ACL store.
    pub fn new() -> Self {
        Self::default()
    }

    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// Hydrates grants loaded from SQLite on boot.
    pub fn hydrate(&self, grants: Vec<RootAclGrant>) {
        if let Ok(mut guard) = self.grants.write() {
            *guard = grants;
        }
    }

    /// Returns true once at least one explicit ACL grant exists in the Hub.
    pub fn is_enforced(&self) -> bool {
        self.grants.read().map(|g| !g.is_empty()).unwrap_or(false)
    }

    /// Lists all ACL grants configured for a specific root.
    pub fn list_for_root(&self, root_id: &str) -> Vec<RootAclGrant> {
        self.grants
            .read()
            .map(|g| {
                g.iter()
                    .filter(|entry| entry.root_id == root_id)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Upserts an ACL grant for `(root_id, principal_type, principal_id)`.
    pub fn upsert_grant(
        &self,
        root_id: &str,
        principal_type: AclPrincipalType,
        principal_id: &str,
        mut permission: AclPermission,
    ) -> RootAclGrant {
        let normalized_principal = if principal_type == AclPrincipalType::Role {
            principal_id.trim().to_ascii_lowercase()
        } else {
            principal_id.trim().to_string()
        };
        if principal_type == AclPrincipalType::Role
            && normalized_principal == "guest_user"
            && permission == AclPermission::ReadWrite
        {
            permission = AclPermission::ReadOnly;
        }

        let now = Self::now_secs();
        let mut guard = self
            .grants
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(existing) = guard.iter_mut().find(|g| {
            g.root_id == root_id
                && g.principal_type == principal_type
                && g.principal_id == normalized_principal
        }) {
            existing.permission = permission;
            existing.updated_at = now;
            return existing.clone();
        }

        let grant_id = format!(
            "acl_{}",
            &hex::encode(
                blake3::hash(
                    format!(
                        "{root_id}:{}:{normalized_principal}",
                        principal_type.as_str()
                    )
                    .as_bytes()
                )
                .as_bytes()
            )[..16]
        );
        let grant = RootAclGrant {
            grant_id,
            root_id: root_id.to_string(),
            principal_type,
            principal_id: normalized_principal,
            permission,
            created_at: now,
            updated_at: now,
        };
        guard.push(grant.clone());
        grant
    }

    /// Deletes a specific ACL grant, returning whether it existed.
    pub fn delete_grant(
        &self,
        root_id: &str,
        principal_type: AclPrincipalType,
        principal_id: &str,
    ) -> bool {
        let normalized = if principal_type == AclPrincipalType::Role {
            principal_id.trim().to_ascii_lowercase()
        } else {
            principal_id.trim().to_string()
        };
        let mut guard = self
            .grants
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.len();
        guard.retain(|g| {
            !(g.root_id == root_id
                && g.principal_type == principal_type
                && g.principal_id == normalized)
        });
        guard.len() != before
    }

    /// Removes all ACL grants associated with a storage root.
    pub fn delete_for_root(&self, root_id: &str) -> usize {
        let mut guard = self
            .grants
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.len();
        guard.retain(|g| g.root_id != root_id);
        before.saturating_sub(guard.len())
    }

    /// Evaluates the effective permission of `(account_id, role)` on `root_id`.
    ///
    /// Precedence:
    /// 1. `SuperAdmin` always receives `ReadWrite`.
    /// 2. Explicit account-level grant `(root_id, account, account_id)`.
    /// 3. Explicit role-level grant `(root_id, role, role.to_string())`.
    /// 4. If any ACL grant is configured on the Hub (fail-closed least privilege), defaults to `None`.
    /// 5. Otherwise (legacy unconfigured single-household Hub), `GuestUser` gets `ReadOnly` and
    ///    `StandardUser`/`HostAdmin` get `ReadWrite`.
    pub fn effective_permission(
        &self,
        root_id: &str,
        account_id: &str,
        role: AccountRole,
    ) -> AclPermission {
        if role == AccountRole::SuperAdmin {
            return AclPermission::ReadWrite;
        }

        let guard = self
            .grants
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let clamp_for_role = |perm: AclPermission| -> AclPermission {
            if role == AccountRole::GuestUser && perm == AclPermission::ReadWrite {
                AclPermission::ReadOnly
            } else {
                perm
            }
        };

        if let Some(acct_grant) = guard.iter().find(|g| {
            g.root_id == root_id
                && g.principal_type == AclPrincipalType::Account
                && g.principal_id == account_id
        }) {
            return clamp_for_role(acct_grant.permission);
        }

        let role_slug = role.to_string();
        if let Some(role_grant) = guard.iter().find(|g| {
            g.root_id == root_id
                && g.principal_type == AclPrincipalType::Role
                && g.principal_id == role_slug
        }) {
            return clamp_for_role(role_grant.permission);
        }

        if !guard.is_empty() {
            return AclPermission::None;
        }

        if role == AccountRole::GuestUser {
            AclPermission::ReadOnly
        } else {
            AclPermission::ReadWrite
        }
    }
}

/// Checks whether `(account_id, role)` has read access to `root_id`.
pub fn can_read_root(state: &AppState, account_id: &str, role: AccountRole, root_id: &str) -> bool {
    state
        .root_acls
        .effective_permission(root_id, account_id, role)
        .can_read()
}

/// Enforces read permission on a specific storage root, returning `403 Forbidden` if denied.
pub fn require_root_read(
    state: &AppState,
    account_id: &str,
    role: AccountRole,
    root_id: &str,
) -> Result<(), ApiErrorResponse> {
    if can_read_root(state, account_id, role, root_id) {
        Ok(())
    } else {
        Err(ApiErrorResponse::forbidden(
            "ROOT_ACL_DENIED",
            format!("You do not have permission to read storage root '{root_id}'"),
        ))
    }
}

/// Enforces write permission on a specific storage root, returning `403 Forbidden` if denied or read-only.
pub fn require_root_write(
    state: &AppState,
    account_id: &str,
    role: AccountRole,
    root_id: &str,
) -> Result<(), ApiErrorResponse> {
    match state
        .root_acls
        .effective_permission(root_id, account_id, role)
    {
        AclPermission::ReadWrite => Ok(()),
        AclPermission::ReadOnly => Err(ApiErrorResponse::forbidden(
            "ROOT_ACL_READ_ONLY",
            format!("Storage root '{root_id}' is granted read-only to this account"),
        )),
        AclPermission::None => Err(ApiErrorResponse::forbidden(
            "ROOT_ACL_DENIED",
            format!("You do not have permission to access storage root '{root_id}'"),
        )),
    }
}

fn normalize_for_prefix(raw: &str) -> std::path::PathBuf {
    let p = Path::new(raw);
    if let Ok(canon) = clean_canonicalize(p) {
        return canon;
    }
    #[cfg(windows)]
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        return Path::new(stripped).to_path_buf();
    }
    p.to_path_buf()
}

/// Resolves which enrolled storage root owns a physical file path on disk (or `fedroot://` virtual root).
pub fn resolve_root_id_for_path(state: &AppState, file_path: &str) -> Option<String> {
    if let Some((virtual_root_id, _)) = crate::routes::federation::parse_fedroot_path(file_path) {
        return Some(virtual_root_id.to_string());
    }
    let target = normalize_for_prefix(file_path);
    let mut best: Option<(usize, String)> = None;
    for root in state.storage_manager.list_roots() {
        let root_path = normalize_for_prefix(&root.canonical_host_path);
        if paths_match_prefix(&target, &root_path) {
            let depth = root_path.components().count();
            if best.as_ref().is_none_or(|(d, _)| depth > *d) {
                best = Some((depth, root.root_id));
            }
        }
    }
    best.map(|(_, id)| id)
}

/// Checks whether `(account_id, role)` may read a media/file path according to its owning root ACL.
pub fn can_read_file_path(
    state: &AppState,
    account_id: &str,
    role: AccountRole,
    file_path: &str,
) -> bool {
    if role == AccountRole::SuperAdmin {
        return true;
    }
    if let Some(root_id) = resolve_root_id_for_path(state, file_path) {
        return can_read_root(state, account_id, role, &root_id);
    }
    !state.root_acls.is_enforced()
}

/// Filters a movie to only versions readable by `(account_id, role)`. Returns `None` if inaccessible.
pub fn filter_movie_for_user(
    state: &AppState,
    account_id: &str,
    role: AccountRole,
    mut movie: Movie,
) -> Option<Movie> {
    if role == AccountRole::SuperAdmin || !state.root_acls.is_enforced() {
        return Some(movie);
    }
    if movie.versions.is_empty() {
        return can_read_file_path(state, account_id, role, &movie.file_id).then_some(movie);
    }
    movie
        .versions
        .retain(|v| can_read_file_path(state, account_id, role, &v.file_id));
    if movie.versions.is_empty() {
        None
    } else {
        Some(movie)
    }
}

/// Filters a series to only seasons/episodes readable by `(account_id, role)`. Returns `None` if empty.
pub fn filter_series_for_user(
    state: &AppState,
    account_id: &str,
    role: AccountRole,
    mut series: Series,
) -> Option<Series> {
    if role == AccountRole::SuperAdmin || !state.root_acls.is_enforced() {
        return Some(series);
    }
    for season in &mut series.seasons {
        season.episodes.retain_mut(|ep| {
            ep.versions
                .retain(|v| can_read_file_path(state, account_id, role, &v.file_id));
            !ep.versions.is_empty()
        });
    }
    series.seasons.retain(|s| !s.episodes.is_empty());
    if series.seasons.is_empty() {
        None
    } else {
        Some(series)
    }
}

/// Checks whether `(account_id, role)` may read a media entity (movie, series, episode, track, photo, etc.).
pub fn can_read_media_id(
    state: &AppState,
    account_id: &str,
    role: AccountRole,
    media_id: &str,
) -> bool {
    if role == AccountRole::SuperAdmin || !state.root_acls.is_enforced() {
        return true;
    }
    let Ok(catalog) = state.media_catalog.read() else {
        return false;
    };
    if let Some(movie) = catalog.get_movie(media_id) {
        return filter_movie_for_user(state, account_id, role, movie.clone()).is_some();
    }
    for series in catalog.all_series() {
        if series.id == media_id {
            return filter_series_for_user(state, account_id, role, series.clone()).is_some();
        }
        for season in &series.seasons {
            if let Some(ep) = season.episodes.iter().find(|e| e.id == media_id) {
                return ep
                    .versions
                    .iter()
                    .any(|v| can_read_file_path(state, account_id, role, &v.file_id));
            }
        }
    }
    if let Some(track) = catalog.all_tracks().into_iter().find(|t| t.id == media_id) {
        return can_read_file_path(state, account_id, role, &track.file_id);
    }
    if let Some(photo) = catalog.all_photos().into_iter().find(|p| p.id == media_id) {
        return can_read_file_path(state, account_id, role, &photo.file_id);
    }
    if let Some(pv) = catalog
        .all_personal_videos()
        .into_iter()
        .find(|v| v.id == media_id)
    {
        return can_read_file_path(state, account_id, role, &pv.file_id);
    }
    if let Some(book) = catalog.all_books().into_iter().find(|b| b.id == media_id) {
        return can_read_file_path(state, account_id, role, &book.file_id);
    }
    drop(catalog);
    if let Ok(proj) = state.federated_catalog.read() {
        if let Some(route) = proj.media_routes.get(media_id) {
            return can_read_root(state, account_id, role, &route.virtual_root_id);
        }
    }
    false
}
