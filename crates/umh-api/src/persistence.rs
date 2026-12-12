//! Durable SQLite persistence & startup hydration helpers for identity, sessions, and devices (`Subphase 1.1.1`).

use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{info, warn};
use umh_core::error::UMHError;
use umh_crypto::audit::{AuditChainBuilder, AuditRecord};
use umh_crypto::pairing::DeviceRole;
use umh_identity::{
    Account, AccountRole, AccountStatus, EnrolledDevice, PersistedSessionSnapshot, Profile,
};
use umh_media::{
    models::{Book, Movie, PersonalVideo, Photo, Series, Track},
    taxonomy::ResolutionLabel,
    watch_history::{PlaybackState, WatchProgress},
};
use umh_storage::{
    CatalogStateRepository, CollectionsPlaylistsRepository, IdentityRepository, MediaFtsDocument,
    MediaSearchRepository, PersistedAccountRecord, PersistedAuditChainRecord,
    PersistedCatalogEntity, PersistedDeviceRecord, PersistedProfileRecord, PersistedRootAclRecord,
    PersistedSessionRecord, PersistedWatchHistoryRecord, RootAclRepository,
};

use crate::{
    middleware::acl::{AclPermission, AclPrincipalType, RootAclGrant},
    state::AppState,
};

fn now_secs_i64() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    )
    .unwrap_or(i64::MAX)
}

fn role_to_db(role: AccountRole) -> &'static str {
    match role {
        AccountRole::SuperAdmin => "SuperAdmin",
        AccountRole::HostAdmin => "Admin",
        AccountRole::StandardUser => "Member",
        AccountRole::GuestUser => "Guest",
    }
}

fn db_to_role(raw: &str) -> AccountRole {
    match raw {
        "SuperAdmin" => AccountRole::SuperAdmin,
        "Admin" => AccountRole::HostAdmin,
        "Member" => AccountRole::StandardUser,
        "Guest" => AccountRole::GuestUser,
        _ => AccountRole::StandardUser,
    }
}

fn device_role_to_db(role: DeviceRole) -> &'static str {
    match role {
        DeviceRole::Client => "Client",
        DeviceRole::StorageNode => "StorageNode",
        DeviceRole::RelayDaemon => "RelayDaemon",
    }
}

fn db_to_device_role(raw: &str) -> DeviceRole {
    match raw {
        "StorageNode" => DeviceRole::StorageNode,
        "RelayDaemon" => DeviceRole::RelayDaemon,
        _ => DeviceRole::Client,
    }
}

fn resolution_bucket_str(res: &ResolutionLabel) -> String {
    match res {
        ResolutionLabel::Res4320p_8K => "8K".to_string(),
        ResolutionLabel::Res2160p_4K => "4K".to_string(),
        ResolutionLabel::Res1440p => "1440p".to_string(),
        ResolutionLabel::Res1080p => "1080p".to_string(),
        ResolutionLabel::Res720p => "720p".to_string(),
        ResolutionLabel::Res480p => "480p".to_string(),
        ResolutionLabel::ResOther(_, h) => format!("{h}p"),
    }
}

fn account_to_record(account: &Account) -> PersistedAccountRecord {
    PersistedAccountRecord {
        account_id: account.id.clone(),
        username: account.username.clone(),
        password_hash: account.password_hash.clone(),
        role: role_to_db(account.role).to_string(),
        totp_secret_enc: account.totp_secret_hash.clone(),
        mfa_enabled: i64::from(account.mfa_enabled),
        is_active: i64::from(account.status.is_active()),
        created_at: account.created_at.to_string(),
        updated_at: account.updated_at.to_string(),
    }
}

fn record_to_account(rec: PersistedAccountRecord) -> Account {
    let created_at = rec.created_at.parse::<u64>().unwrap_or(0);
    let updated_at = rec.updated_at.parse::<u64>().unwrap_or(created_at);
    Account {
        id: rec.account_id,
        username: rec.username,
        password_hash: rec.password_hash,
        role: db_to_role(&rec.role),
        status: if rec.is_active != 0 {
            AccountStatus::Active
        } else {
            AccountStatus::Suspended
        },
        totp_secret_hash: rec.totp_secret_enc,
        mfa_enabled: rec.mfa_enabled != 0,
        created_at,
        updated_at,
    }
}

fn profile_to_record(profile: &Profile) -> PersistedProfileRecord {
    PersistedProfileRecord {
        profile_id: profile.id.clone(),
        account_id: profile.account_id.clone(),
        profile_name: profile.name.clone(),
        is_kids: i64::from(profile.is_kids),
        pin_hash: profile.pin_hash.clone(),
        avatar_url: profile.avatar.clone(),
        content_rating_ceiling: profile.content_rating_ceiling.clone(),
        created_at: profile.created_at.to_string(),
    }
}

fn record_to_profile(rec: PersistedProfileRecord) -> Profile {
    Profile {
        id: rec.profile_id,
        account_id: rec.account_id,
        name: rec.profile_name,
        avatar: rec.avatar_url,
        pin_hash: rec.pin_hash,
        is_kids: rec.is_kids != 0,
        content_rating_ceiling: rec.content_rating_ceiling,
        created_at: rec.created_at.parse::<u64>().unwrap_or(0),
    }
}

fn device_to_record(dev: &EnrolledDevice) -> PersistedDeviceRecord {
    let granted_root_ids =
        serde_json::to_string(&dev.granted_root_ids).unwrap_or_else(|_| "[]".to_string());
    PersistedDeviceRecord {
        device_id: dev.device_id.clone(),
        public_key_ed25519: dev.signing_public_hex.clone(),
        public_key_x25519: dev.agreement_public_hex.clone(),
        visual_fingerprint: dev.visual_fingerprint.clone(),
        device_name: dev.device_name.clone(),
        device_type: device_role_to_db(dev.role).to_string(),
        enrolled_by_account_id: if dev.enrolled_by_account_id.is_empty() {
            None
        } else {
            Some(dev.enrolled_by_account_id.clone())
        },
        enrolled_at: dev.enrolled_at_epoch_secs.to_string(),
        last_seen_at: dev.last_seen_epoch_secs.to_string(),
        is_revoked: i64::from(dev.is_revoked),
        granted_root_ids,
    }
}

fn record_to_device(rec: PersistedDeviceRecord) -> EnrolledDevice {
    let enrolled_at_epoch_secs = rec.enrolled_at.parse::<u64>().unwrap_or(0);
    let last_seen_epoch_secs = rec
        .last_seen_at
        .parse::<u64>()
        .unwrap_or(enrolled_at_epoch_secs);
    let granted_root_ids: Vec<String> =
        serde_json::from_str(&rec.granted_root_ids).unwrap_or_default();
    EnrolledDevice {
        device_id: rec.device_id,
        device_name: rec.device_name,
        role: db_to_device_role(&rec.device_type),
        visual_fingerprint: rec.visual_fingerprint,
        signing_public_hex: rec.public_key_ed25519,
        agreement_public_hex: rec.public_key_x25519,
        enrolled_by_account_id: rec.enrolled_by_account_id.unwrap_or_default(),
        granted_root_ids,
        enrolled_at_epoch_secs,
        last_seen_epoch_secs,
        is_revoked: rec.is_revoked != 0,
    }
}

fn snapshot_to_record(snap: &PersistedSessionSnapshot) -> PersistedSessionRecord {
    let hist_hex: Vec<String> = snap
        .historical_refresh_hashes
        .iter()
        .map(hex::encode)
        .collect();
    PersistedSessionRecord {
        session_id: snap.session_id.clone(),
        account_id: snap.account_id.clone(),
        profile_id: snap.profile_id.clone(),
        device_id: snap.device_id.clone(),
        role: role_to_db(snap.role).to_string(),
        current_refresh_token_hash: snap.current_refresh_token_hash.to_vec(),
        historical_refresh_hashes_json: serde_json::to_string(&hist_hex)
            .unwrap_or_else(|_| "[]".to_string()),
        generation: i64::try_from(snap.generation).unwrap_or(1),
        created_at: i64::try_from(snap.created_at).unwrap_or(0),
        last_active_at: i64::try_from(snap.last_active_at).unwrap_or(0),
        refresh_expires_at: i64::try_from(snap.refresh_expires_at).unwrap_or(0),
    }
}

fn record_to_snapshot(rec: PersistedSessionRecord) -> Option<PersistedSessionSnapshot> {
    if rec.current_refresh_token_hash.len() != 32 {
        return None;
    }
    let mut cur_hash = [0u8; 32];
    cur_hash.copy_from_slice(&rec.current_refresh_token_hash);

    let hist_hex: Vec<String> =
        serde_json::from_str(&rec.historical_refresh_hashes_json).unwrap_or_default();
    let mut historical_refresh_hashes = Vec::with_capacity(hist_hex.len());
    for h in hist_hex {
        if let Ok(bytes) = hex::decode(&h) {
            if bytes.len() == 32 {
                let mut arr = [0u8; 32];
                arr.copy_from_slice(&bytes);
                historical_refresh_hashes.push(arr);
            }
        }
    }

    Some(PersistedSessionSnapshot {
        session_id: rec.session_id,
        account_id: rec.account_id,
        profile_id: rec.profile_id,
        device_id: rec.device_id,
        role: db_to_role(&rec.role),
        current_refresh_token_hash: cur_hash,
        historical_refresh_hashes,
        generation: u64::try_from(rec.generation).unwrap_or(1),
        created_at: u64::try_from(rec.created_at).unwrap_or(0),
        last_active_at: u64::try_from(rec.last_active_at).unwrap_or(0),
        refresh_expires_at: u64::try_from(rec.refresh_expires_at).unwrap_or(0),
    })
}

impl AppState {
    fn identity_repo(&self) -> Option<IdentityRepository> {
        self.db
            .as_ref()
            .map(|d| IdentityRepository::new((**d).clone()))
    }

    fn catalog_repo(&self) -> Option<CatalogStateRepository> {
        self.db
            .as_ref()
            .map(|d| CatalogStateRepository::new((**d).clone()))
    }

    fn acl_repo(&self) -> Option<RootAclRepository> {
        self.db
            .as_ref()
            .map(|d| RootAclRepository::new((**d).clone()))
    }

    pub(crate) fn media_search_repo(&self) -> Option<MediaSearchRepository> {
        self.db
            .as_ref()
            .map(|d| MediaSearchRepository::new((**d).clone()))
    }

    pub(crate) fn collections_repo(&self) -> Option<CollectionsPlaylistsRepository> {
        self.db
            .as_ref()
            .map(|d| CollectionsPlaylistsRepository::new((**d).clone()))
    }

    /// Hydrates persisted accounts, profiles, bootstrap status, enrolled devices, sessions, and
    /// revocations from SQLite on server boot (`Subphase 1.1.1`).
    pub async fn hydrate_identity_from_db(&self) -> Result<usize, UMHError> {
        let Some(repo) = self.identity_repo() else {
            return Ok(0);
        };

        let accounts = repo.list_accounts().await?;
        let account_count = accounts.len();
        for rec in accounts {
            let acct = record_to_account(rec);
            if let Err(e) = self.account_manager.insert_account(acct) {
                warn!("Failed to hydrate persisted account: {e}");
            }
        }

        if account_count > 0 {
            self.bootstrap_manager.mark_completed();
        }

        let profiles = repo.list_profiles().await?;
        for rec in profiles {
            let prof = record_to_profile(rec);
            if let Err(e) = self.account_manager.insert_profile(prof) {
                warn!("Failed to hydrate persisted profile: {e}");
            }
        }

        let devices: Vec<EnrolledDevice> = repo
            .list_devices()
            .await?
            .into_iter()
            .map(record_to_device)
            .collect();
        let device_count = devices.len();
        self.device_manager.hydrate_devices(devices).await;

        let sessions: Vec<PersistedSessionSnapshot> = repo
            .list_active_sessions(now_secs_i64())
            .await?
            .into_iter()
            .filter_map(record_to_snapshot)
            .collect();
        let session_count = sessions.len();

        let revocations = repo.list_revocations().await?;
        let mut revoked_sessions = Vec::new();
        let mut revoked_devices = Vec::new();
        let mut revoked_accounts = Vec::new();
        for rev in revocations {
            match rev.kind.as_str() {
                "session" => revoked_sessions.push(rev.target_id),
                "device" => revoked_devices.push(rev.target_id),
                "account" => revoked_accounts.push(rev.target_id),
                _ => {}
            }
        }

        if let Err(e) = self.session_token_manager.hydrate(
            sessions,
            revoked_sessions,
            revoked_devices,
            revoked_accounts,
        ) {
            warn!("Failed to hydrate persisted sessions/revocations: {e}");
        }

        if let Some(acl_repo) = self.acl_repo() {
            let acl_rows = acl_repo.list_all().await?;
            let hydrated_acls: Vec<RootAclGrant> = acl_rows
                .into_iter()
                .filter_map(|r| {
                    let principal_type = AclPrincipalType::parse_str(&r.principal_type)?;
                    let permission = AclPermission::parse_str(&r.permission)?;
                    Some(RootAclGrant {
                        grant_id: r.grant_id,
                        root_id: r.root_id,
                        principal_type,
                        principal_id: r.principal_id,
                        permission,
                        created_at: u64::try_from(r.created_at).unwrap_or(0),
                        updated_at: u64::try_from(r.updated_at).unwrap_or(0),
                    })
                })
                .collect();
            self.root_acls.hydrate(hydrated_acls);
        }

        info!(
            accounts = account_count,
            devices = device_count,
            sessions = session_count,
            bootstrap_pending = self.bootstrap_manager.is_pending(),
            "Hydrated durable identity state from SQLite"
        );
        Ok(account_count)
    }

    /// Persists an ACL grant record to SQLite.
    pub async fn persist_root_acl_grant(&self, grant: &RootAclGrant) {
        let Some(repo) = self.acl_repo() else {
            return;
        };
        let rec = PersistedRootAclRecord {
            grant_id: grant.grant_id.clone(),
            root_id: grant.root_id.clone(),
            principal_type: grant.principal_type.as_str().to_string(),
            principal_id: grant.principal_id.clone(),
            permission: grant.permission.as_str().to_string(),
            created_at: i64::try_from(grant.created_at).unwrap_or(0),
            updated_at: i64::try_from(grant.updated_at).unwrap_or(0),
        };
        if let Err(e) = repo.upsert_grant(&rec).await {
            warn!(grant_id = %grant.grant_id, "Failed to persist root ACL grant: {e}");
        }
    }

    /// Removes a specific ACL grant record from SQLite.
    pub async fn persist_root_acl_delete(
        &self,
        root_id: &str,
        principal_type: AclPrincipalType,
        principal_id: &str,
    ) {
        let Some(repo) = self.acl_repo() else {
            return;
        };
        if let Err(e) = repo
            .delete_grant(root_id, principal_type.as_str(), principal_id)
            .await
        {
            warn!(root_id = %root_id, "Failed to delete persisted root ACL grant: {e}");
        }
    }

    /// Removes all ACL grant records for a deleted/unmounted root from SQLite.
    pub async fn persist_root_acl_purge(&self, root_id: &str) {
        let Some(repo) = self.acl_repo() else {
            return;
        };
        if let Err(e) = repo.delete_grants_for_root(root_id).await {
            warn!(root_id = %root_id, "Failed to purge persisted ACL grants for root: {e}");
        }
    }

    /// Persists an account record to SQLite when DB backing is enabled.
    pub async fn persist_account(&self, account: &Account) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo.upsert_account(&account_to_record(account)).await {
            warn!(account_id = %account.id, "Failed to persist account: {e}");
        }
    }

    /// Persists an updated account password hash to SQLite when DB backing is enabled.
    pub async fn persist_account_password(
        &self,
        account_id: &str,
        password_hash: &str,
        updated_at: u64,
    ) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo
            .update_password_hash(account_id, password_hash, &updated_at.to_string())
            .await
        {
            warn!(account_id = %account_id, "Failed to persist password update: {e}");
        }
    }

    /// Persists an account-level revocation record to SQLite.
    pub async fn persist_account_revocation(&self, account_id: &str) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo
            .insert_revocation("account", account_id, now_secs_i64())
            .await
        {
            warn!(account_id = %account_id, "Failed to persist account revocation: {e}");
        }
    }

    /// Removes an account-level revocation record from SQLite (e.g. upon reactivation).
    pub async fn clear_account_revocation(&self, account_id: &str) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo.delete_revocation("account", account_id).await {
            warn!(account_id = %account_id, "Failed to clear account revocation: {e}");
        }
    }

    /// Permanently deletes an account (plus profiles & sessions) from SQLite and records revocation.
    pub async fn persist_account_deletion(&self, account_id: &str) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo.delete_account(account_id).await {
            warn!(account_id = %account_id, "Failed to delete persisted account: {e}");
        }
        if let Err(e) = repo
            .insert_revocation("account", account_id, now_secs_i64())
            .await
        {
            warn!(account_id = %account_id, "Failed to persist deleted account revocation: {e}");
        }
    }

    /// Persists a household profile record to SQLite when DB backing is enabled.
    pub async fn persist_profile(&self, profile: &Profile) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo.upsert_profile(&profile_to_record(profile)).await {
            warn!(profile_id = %profile.id, "Failed to persist profile: {e}");
        }
    }

    /// Snapshots and persists an active refresh session to SQLite when DB backing is enabled.
    pub async fn persist_session(&self, session_id: &str) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        let Some(snap) = self.session_token_manager.get_session_snapshot(session_id) else {
            return;
        };
        if let Err(e) = repo.upsert_session(&snapshot_to_record(&snap)).await {
            warn!(session_id = %session_id, "Failed to persist session: {e}");
        }
    }

    /// Deletes a session from `auth_sessions` and records a durable revocation entry.
    pub async fn persist_session_revocation(&self, session_id: &str) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo.delete_session(session_id).await {
            warn!(session_id = %session_id, "Failed to delete revoked session: {e}");
        }
        if let Err(e) = repo
            .insert_revocation("session", session_id, now_secs_i64())
            .await
        {
            warn!(session_id = %session_id, "Failed to persist session revocation: {e}");
        }
    }

    /// Persists an enrolled device record to SQLite when DB backing is enabled.
    pub async fn persist_device(&self, device: &EnrolledDevice) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo.upsert_device(&device_to_record(device)).await {
            warn!(device_id = %device.device_id, "Failed to persist enrolled device: {e}");
        }
    }

    /// Persists device revocation across `devices`, `auth_sessions`, and `auth_revocations`.
    pub async fn persist_device_revocation(&self, device_id: &str) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo.mark_device_revoked(device_id).await {
            warn!(device_id = %device_id, "Failed to mark device revoked in DB: {e}");
        }
        if let Err(e) = repo.delete_sessions_for_device(device_id).await {
            warn!(device_id = %device_id, "Failed to purge revoked device sessions: {e}");
        }
        if let Err(e) = repo
            .insert_revocation("device", device_id, now_secs_i64())
            .await
        {
            warn!(device_id = %device_id, "Failed to persist device revocation: {e}");
        }
    }

    /// Persists an enrolled device's `last_seen_at` timestamp to SQLite.
    pub async fn persist_device_last_seen(&self, device_id: &str, now_epoch_secs: u64) {
        let Some(repo) = self.identity_repo() else {
            return;
        };
        if let Err(e) = repo
            .update_device_last_seen(device_id, &now_epoch_secs.to_string())
            .await
        {
            warn!(device_id = %device_id, "Failed to persist device last_seen: {e}");
        }
    }

    /// Hydrates media catalog, scanner mtimes, watch history, favorites, and the BLAKE3 audit chain
    /// from SQLite on server boot (`Subphase 1.1.2`).
    pub async fn hydrate_catalog_history_and_audit_from_db(&self) -> Result<usize, UMHError> {
        let Some(repo) = self.catalog_repo() else {
            return Ok(0);
        };

        let entities = repo.list_catalog_entities().await?;
        let mut hydrated_entities = 0usize;
        if let Ok(mut catalog) = self.media_catalog.write() {
            for ent in entities {
                match ent.domain.as_str() {
                    "Movie" => {
                        if let Ok(m) = serde_json::from_str::<Movie>(&ent.payload_json) {
                            catalog.insert_movie(m);
                            hydrated_entities += 1;
                        }
                    }
                    "Series" => {
                        if let Ok(s) = serde_json::from_str::<Series>(&ent.payload_json) {
                            catalog.insert_series(s);
                            hydrated_entities += 1;
                        }
                    }
                    "Track" => {
                        if let Ok(t) = serde_json::from_str::<Track>(&ent.payload_json) {
                            catalog.insert_track(t);
                            hydrated_entities += 1;
                        }
                    }
                    "Photo" => {
                        if let Ok(p) = serde_json::from_str::<Photo>(&ent.payload_json) {
                            catalog.insert_photo(p);
                            hydrated_entities += 1;
                        }
                    }
                    "PersonalVideo" => {
                        if let Ok(v) = serde_json::from_str::<PersonalVideo>(&ent.payload_json) {
                            catalog.insert_personal_video(v);
                            hydrated_entities += 1;
                        }
                    }
                    "Book" => {
                        if let Ok(b) = serde_json::from_str::<Book>(&ent.payload_json) {
                            catalog.insert_book(b);
                            hydrated_entities += 1;
                        }
                    }
                    _ => {}
                }
            }
            catalog.consolidate_movie_versions();
        }

        let mtimes = repo.list_scanned_mtimes().await?;
        let mtime_count = mtimes.len();
        if let Ok(mut map) = self.scanned_file_mtimes.write() {
            for entry in mtimes {
                if let Ok(ts) = u64::try_from(entry.mtime_secs) {
                    map.insert(entry.file_path, ts);
                }
            }
        }

        let wh_rows = repo.list_watch_history().await?;
        let wh_count = wh_rows.len();
        let watch_records: Vec<WatchProgress> = wh_rows
            .into_iter()
            .map(|r| {
                let state = match r.state.as_str() {
                    "InProgress" => PlaybackState::InProgress,
                    "Completed" => PlaybackState::Completed,
                    _ => PlaybackState::Unplayed,
                };
                WatchProgress {
                    media_id: r.media_id,
                    profile_id: r.profile_id,
                    position_secs: u32::try_from(r.position_secs).unwrap_or(0),
                    duration_secs: u32::try_from(r.duration_secs).unwrap_or(0),
                    state,
                    progress_ratio: r.progress_ratio as f32,
                    play_count: u32::try_from(r.play_count).unwrap_or(0),
                    last_played_at: r.last_played_at,
                    device_id: r.device_id,
                    selected_audio_stream: r
                        .selected_audio_stream
                        .and_then(|v| u32::try_from(v).ok()),
                    selected_subtitle_stream: r
                        .selected_subtitle_stream
                        .and_then(|v| u32::try_from(v).ok()),
                    subtitle_enabled: r.subtitle_enabled != 0,
                }
            })
            .collect();
        self.watch_history.hydrate_records(watch_records);

        let fav_rows = repo.list_favorites().await?;
        let fav_count = fav_rows.len();
        if let Ok(mut favs) = self.favorites.write() {
            for row in fav_rows {
                favs.insert((row.profile_id, row.media_id), row.added_at);
            }
        }

        if let Some(search_repo) = self.media_search_repo() {
            if let Ok(tag_rows) = search_repo.list_all_persisted_tags().await {
                if let Ok(mut map) = self.user_tags.write() {
                    for row in tag_rows {
                        let entry = map.entry((row.profile_id, row.entity_id)).or_default();
                        if !entry.contains(&row.tag) {
                            entry.push(row.tag);
                        }
                    }
                }
            }
        }

        let audit_rows = repo.list_audit_records().await?;
        let audit_count = audit_rows.len();
        if !audit_rows.is_empty() {
            let mut decoded: Vec<AuditRecord> = Vec::with_capacity(audit_rows.len());
            for row in audit_rows {
                if let Ok(rec) = serde_json::from_str::<AuditRecord>(&row.record_json) {
                    decoded.push(rec);
                }
            }
            let host_id = hex::encode(self.device_keypair.signing_public());
            match AuditChainBuilder::resume_from_existing(&host_id, decoded) {
                Ok(resumed) => {
                    let mut lock = self
                        .audit_chain
                        .write()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    *lock = resumed;
                }
                Err(e) => {
                    warn!("Audit chain continuity verification failed during boot hydration: {e}");
                }
            }
        }

        info!(
            entities = hydrated_entities,
            mtimes = mtime_count,
            watch_history = wh_count,
            favorites = fav_count,
            audit_records = audit_count,
            "Hydrated durable media catalog, watch history, favorites, and audit chain from SQLite"
        );
        self.sync_catalog_to_fts5().await;
        Ok(hydrated_entities)
    }

    /// Snapshots all indexed catalog entities and file mtimes to SQLite.
    pub async fn persist_catalog_snapshot_and_mtimes(&self) {
        let Some(repo) = self.catalog_repo() else {
            return;
        };
        let now = now_secs_i64();

        let entities: Vec<PersistedCatalogEntity> = if let Ok(catalog) = self.media_catalog.read() {
            let mut list = Vec::new();
            for m in catalog.all_movies() {
                if let Ok(payload_json) = serde_json::to_string(m) {
                    list.push(PersistedCatalogEntity {
                        entity_id: m.id.clone(),
                        domain: "Movie".to_string(),
                        title: m.title.clone(),
                        sort_title: m.sort_title.clone(),
                        payload_json,
                        updated_at: now,
                    });
                }
            }
            for s in catalog.all_series() {
                if let Ok(payload_json) = serde_json::to_string(s) {
                    list.push(PersistedCatalogEntity {
                        entity_id: s.id.clone(),
                        domain: "Series".to_string(),
                        title: s.title.clone(),
                        sort_title: s.sort_title.clone(),
                        payload_json,
                        updated_at: now,
                    });
                }
            }
            for t in catalog.all_tracks() {
                if let Ok(payload_json) = serde_json::to_string(t) {
                    list.push(PersistedCatalogEntity {
                        entity_id: t.id.clone(),
                        domain: "Track".to_string(),
                        title: t.title.clone(),
                        sort_title: t.title.clone(),
                        payload_json,
                        updated_at: now,
                    });
                }
            }
            for p in catalog.all_photos() {
                if let Ok(payload_json) = serde_json::to_string(p) {
                    list.push(PersistedCatalogEntity {
                        entity_id: p.id.clone(),
                        domain: "Photo".to_string(),
                        title: p.title.clone(),
                        sort_title: p.title.clone(),
                        payload_json,
                        updated_at: now,
                    });
                }
            }
            for v in catalog.all_personal_videos() {
                if let Ok(payload_json) = serde_json::to_string(v) {
                    list.push(PersistedCatalogEntity {
                        entity_id: v.id.clone(),
                        domain: "PersonalVideo".to_string(),
                        title: v.title.clone(),
                        sort_title: v.title.clone(),
                        payload_json,
                        updated_at: now,
                    });
                }
            }
            for b in catalog.all_books() {
                if let Ok(payload_json) = serde_json::to_string(b) {
                    list.push(PersistedCatalogEntity {
                        entity_id: b.id.clone(),
                        domain: "Book".to_string(),
                        title: b.title.clone(),
                        sort_title: b.title.clone(),
                        payload_json,
                        updated_at: now,
                    });
                }
            }
            list
        } else {
            Vec::new()
        };

        let mtimes: Vec<(String, i64)> = if let Ok(map) = self.scanned_file_mtimes.read() {
            map.iter()
                .map(|(k, v)| (k.clone(), i64::try_from(*v).unwrap_or(0)))
                .collect()
        } else {
            Vec::new()
        };

        if let Err(e) = repo.upsert_catalog_entities(&entities).await {
            warn!("Failed to persist catalog snapshot: {e}");
        }
        if let Err(e) = repo.upsert_scanned_mtimes(&mtimes, now).await {
            warn!("Failed to persist scanner file mtimes: {e}");
        }
        self.sync_catalog_to_fts5().await;
    }

    /// Rebuilds the SQLite FTS5 & facet index from the in-memory `MediaCatalog` and custom user tags.
    pub async fn sync_catalog_to_fts5(&self) {
        let Some(search_repo) = self.media_search_repo() else {
            return;
        };
        let now = now_secs_i64();
        let tags_snapshot: std::collections::HashMap<String, Vec<String>> =
            if let Ok(tags_map) = self.user_tags.read() {
                let mut agg: std::collections::HashMap<String, Vec<String>> =
                    std::collections::HashMap::new();
                for ((_, entity_id), tag_list) in tags_map.iter() {
                    let target = agg.entry(entity_id.clone()).or_default();
                    for t in tag_list {
                        if !target.contains(t) {
                            target.push(t.clone());
                        }
                    }
                }
                agg
            } else {
                std::collections::HashMap::new()
            };

        let docs: Vec<MediaFtsDocument> = if let Ok(catalog) = self.media_catalog.read() {
            let mut out = Vec::new();
            for m in catalog.all_movies() {
                let mut crew: Vec<String> = m.cast.iter().map(|c| c.name.clone()).collect();
                crew.extend(m.directors.iter().cloned());
                crew.extend(m.writers.iter().cloned());
                let genres = m
                    .genres
                    .iter()
                    .map(|g| g.display_name().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                let primary_ver = m.versions.first();
                let res = primary_ver
                    .map(|v| resolution_bucket_str(&v.resolution))
                    .unwrap_or_default();
                let codec = primary_ver
                    .map(|v| v.video_codec.clone())
                    .unwrap_or_default();
                let filenames = m
                    .versions
                    .iter()
                    .map(|v| v.file_id.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                let tags = tags_snapshot
                    .get(&m.id)
                    .map(|t| t.join(", "))
                    .unwrap_or_default();
                out.push(MediaFtsDocument {
                    entity_id: m.id.clone(),
                    domain: "Movie".to_string(),
                    title: m.title.clone(),
                    sort_title: m.sort_title.clone(),
                    overview: format!(
                        "{} {} {}",
                        m.overview.as_deref().unwrap_or(""),
                        m.tagline.as_deref().unwrap_or(""),
                        m.studio.as_deref().unwrap_or("")
                    )
                    .trim()
                    .to_string(),
                    cast_crew: crew.join(" "),
                    genres,
                    tags,
                    filename: if filenames.is_empty() {
                        m.file_id.clone()
                    } else {
                        filenames
                    },
                    exif_meta: String::new(),
                    release_year: m.release_year,
                    resolution: res,
                    codec,
                    updated_at: now,
                });
            }
            for s in catalog.all_series() {
                let genres = s
                    .genres
                    .iter()
                    .map(|g| g.display_name().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut all_vers = s
                    .seasons
                    .iter()
                    .flat_map(|sec| sec.episodes.iter())
                    .flat_map(|ep| ep.versions.iter());
                let first_ver = all_vers.next();
                let res = first_ver
                    .map(|v| resolution_bucket_str(&v.resolution))
                    .unwrap_or_default();
                let codec = first_ver.map(|v| v.video_codec.clone()).unwrap_or_default();
                let filenames = s
                    .seasons
                    .iter()
                    .flat_map(|sec| sec.episodes.iter())
                    .map(|ep| ep.title.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                let tags = tags_snapshot
                    .get(&s.id)
                    .map(|t| t.join(", "))
                    .unwrap_or_default();
                out.push(MediaFtsDocument {
                    entity_id: s.id.clone(),
                    domain: "Series".to_string(),
                    title: s.title.clone(),
                    sort_title: s.sort_title.clone(),
                    overview: format!(
                        "{} {}",
                        s.overview.as_deref().unwrap_or(""),
                        s.network.as_deref().unwrap_or("")
                    )
                    .trim()
                    .to_string(),
                    cast_crew: String::new(),
                    genres,
                    tags,
                    filename: filenames,
                    exif_meta: String::new(),
                    release_year: s.first_aired_year,
                    resolution: res,
                    codec,
                    updated_at: now,
                });
            }
            for t in catalog.all_tracks() {
                let genres = t
                    .genres
                    .iter()
                    .map(|g| g.display_name().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                let tags = tags_snapshot
                    .get(&t.id)
                    .map(|tg| tg.join(", "))
                    .unwrap_or_default();
                out.push(MediaFtsDocument {
                    entity_id: t.id.clone(),
                    domain: "Track".to_string(),
                    title: t.title.clone(),
                    sort_title: t.title.clone(),
                    overview: t.album.clone(),
                    cast_crew: format!("{} {}", t.artist, t.album_artist.as_deref().unwrap_or(""))
                        .trim()
                        .to_string(),
                    genres,
                    tags,
                    filename: t.file_id.clone(),
                    exif_meta: String::new(),
                    release_year: t.release_year,
                    resolution: String::new(),
                    codec: "audio".to_string(),
                    updated_at: now,
                });
            }
            for p in catalog.all_photos() {
                let tags = tags_snapshot
                    .get(&p.id)
                    .map(|tg| tg.join(", "))
                    .unwrap_or_default();
                let res = ResolutionLabel::from_dimensions(p.width.max(1), p.height.max(1));
                out.push(MediaFtsDocument {
                    entity_id: p.id.clone(),
                    domain: "Photo".to_string(),
                    title: p.title.clone(),
                    sort_title: p.title.clone(),
                    overview: p.date_taken.clone().unwrap_or_default(),
                    cast_crew: String::new(),
                    genres: String::new(),
                    tags,
                    filename: p.file_id.clone(),
                    exif_meta: format!(
                        "{} {} {} {} {} {} {}",
                        p.camera_make.as_deref().unwrap_or(""),
                        p.camera_model.as_deref().unwrap_or(""),
                        p.lens_model.as_deref().unwrap_or(""),
                        p.iso.map(|v| format!("ISO{v}")).unwrap_or_default(),
                        p.f_number.map(|f| format!("f/{f:.1}")).unwrap_or_default(),
                        p.focal_length_mm
                            .map(|fl| format!("{fl:.0}mm"))
                            .unwrap_or_default(),
                        if p.has_gps { "gps" } else { "" }
                    )
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
                    release_year: p
                        .date_taken
                        .as_deref()
                        .and_then(|d| d.get(0..4))
                        .and_then(|y| y.parse::<i32>().ok()),
                    resolution: resolution_bucket_str(&res),
                    codec: "image".to_string(),
                    updated_at: now,
                });
            }
            out
        } else {
            Vec::new()
        };

        if let Err(e) = search_repo.upsert_media_documents_batch(&docs).await {
            warn!("Failed syncing catalog to SQLite FTS5 index: {e}");
        }
    }

    /// Persists adding a custom user tag to SQLite and refreshing FTS5.
    pub async fn persist_tag_add(
        &self,
        profile_id: &str,
        entity_id: &str,
        tag: &str,
        created_at: &str,
    ) {
        let Some(repo) = self.media_search_repo() else {
            return;
        };
        if let Err(e) = repo.add_tag(profile_id, entity_id, tag, created_at).await {
            warn!(entity_id = %entity_id, tag = %tag, "Failed persisting tag: {e}");
        }
    }

    /// Persists removing a custom user tag from SQLite and refreshing FTS5.
    pub async fn persist_tag_remove(&self, profile_id: &str, entity_id: &str, tag: &str) {
        let Some(repo) = self.media_search_repo() else {
            return;
        };
        if let Err(e) = repo.remove_tag(profile_id, entity_id, tag).await {
            warn!(entity_id = %entity_id, tag = %tag, "Failed removing persisted tag: {e}");
        }
    }

    /// Persists a watch history progress entry to SQLite and broadcasts a profile-scoped WS delta.
    pub async fn persist_watch_progress(&self, rec: &WatchProgress) {
        self.persist_watch_progress_for_account(rec, None).await;
    }

    /// Persists watch progress with explicit account attribution for WebSocket profile isolation.
    pub async fn persist_watch_progress_for_account(
        &self,
        rec: &WatchProgress,
        account_id: Option<&str>,
    ) {
        self.ws_hub
            .publish_watch_progress(rec, account_id.map(ToString::to_string), false);
        let Some(repo) = self.catalog_repo() else {
            return;
        };
        let row = PersistedWatchHistoryRecord {
            profile_id: rec.profile_id.clone(),
            media_id: rec.media_id.clone(),
            position_secs: i64::from(rec.position_secs),
            duration_secs: i64::from(rec.duration_secs),
            state: rec.state.as_str().to_string(),
            progress_ratio: f64::from(rec.progress_ratio),
            play_count: i64::from(rec.play_count),
            last_played_at: rec.last_played_at.clone(),
            device_id: rec.device_id.clone(),
            selected_audio_stream: rec.selected_audio_stream.map(i64::from),
            selected_subtitle_stream: rec.selected_subtitle_stream.map(i64::from),
            subtitle_enabled: i64::from(rec.subtitle_enabled),
        };
        if let Err(e) = repo.upsert_watch_progress(&row).await {
            warn!(media_id = %rec.media_id, "Failed to persist watch progress: {e}");
        }
    }

    /// Removes a watch progress entry from SQLite and notifies active profile WebSocket sessions.
    pub async fn delete_watch_progress(&self, profile_id: &str, media_id: &str) {
        let tombstone = WatchProgress {
            media_id: media_id.to_string(),
            profile_id: profile_id.to_string(),
            position_secs: 0,
            duration_secs: 0,
            state: umh_media::PlaybackState::Unplayed,
            progress_ratio: 0.0,
            play_count: 0,
            last_played_at: String::new(),
            device_id: None,
            selected_audio_stream: None,
            selected_subtitle_stream: None,
            subtitle_enabled: false,
        };
        self.ws_hub.publish_watch_progress(&tombstone, None, true);
        let Some(repo) = self.catalog_repo() else {
            return;
        };
        if let Err(e) = repo.delete_watch_progress(profile_id, media_id).await {
            warn!(media_id = %media_id, "Failed to delete persisted watch progress: {e}");
        }
    }

    /// Persists a favorite item addition to SQLite.
    pub async fn persist_favorite_add(&self, profile_id: &str, media_id: &str, added_at: &str) {
        let Some(repo) = self.catalog_repo() else {
            return;
        };
        if let Err(e) = repo.add_favorite(profile_id, media_id, added_at).await {
            warn!(media_id = %media_id, "Failed to persist favorite: {e}");
        }
    }

    /// Removes a favorite item from SQLite.
    pub async fn persist_favorite_remove(&self, profile_id: &str, media_id: &str) {
        let Some(repo) = self.catalog_repo() else {
            return;
        };
        if let Err(e) = repo.remove_favorite(profile_id, media_id).await {
            warn!(media_id = %media_id, "Failed to remove persisted favorite: {e}");
        }
    }

    /// Persists a single cryptographic audit record to SQLite.
    pub async fn persist_audit_record(&self, record: &AuditRecord) {
        let Some(repo) = self.catalog_repo() else {
            return;
        };
        let Ok(record_json) = serde_json::to_string(record) else {
            return;
        };
        let row = PersistedAuditChainRecord {
            sequence_number: i64::try_from(record.sequence_number).unwrap_or(0),
            timestamp_utc_ms: i64::try_from(record.timestamp_utc_ms).unwrap_or(0),
            event_type: format!("{:?}", record.event_type),
            resource_urn: record.resource_urn.clone(),
            prev_chain_hash: record.prev_chain_hash.to_vec(),
            entry_hash: record.entry_hash.to_vec(),
            record_json,
        };
        if let Err(e) = repo.append_audit_record(&row).await {
            warn!(
                seq = record.sequence_number,
                "Failed to persist audit record: {e}"
            );
        }
    }
}
