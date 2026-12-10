//! Identity, Session, Revocation, and Enrolled Device SQLite Repository.
//!
//! Provides durable persistence for `accounts`, `profiles`, `devices`,
//! `auth_sessions`, and `auth_revocations` (`FR-IAM-001`..`009`, `NFR-SEC-003`).

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tracing::debug;
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Persisted account row stored in SQLite (`accounts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedAccountRecord {
    /// Unique account identifier.
    pub account_id: String,
    /// Lowercased unique username.
    pub username: String,
    /// Argon2id password hash string.
    pub password_hash: String,
    /// DB role string (`SuperAdmin`, `Admin`, `Member`, `Guest`).
    pub role: String,
    /// Optional encrypted/hashed TOTP secret.
    pub totp_secret_enc: Option<String>,
    /// Whether MFA is active (`0` or `1`).
    pub mfa_enabled: i64,
    /// Whether account is active (`1`) or suspended (`0`).
    pub is_active: i64,
    /// Epoch seconds creation timestamp (stored as string in 0001 schema).
    pub created_at: String,
    /// Epoch seconds update timestamp (stored as string in 0001 schema).
    pub updated_at: String,
}

/// Persisted household profile row stored in SQLite (`profiles`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedProfileRecord {
    /// Unique profile identifier.
    pub profile_id: String,
    /// Owning account identifier.
    pub account_id: String,
    /// Profile display name.
    pub profile_name: String,
    /// Kids flag (`0` or `1`).
    pub is_kids: i64,
    /// Optional Argon2id lock PIN hash.
    pub pin_hash: Option<String>,
    /// Optional avatar URI.
    pub avatar_url: Option<String>,
    /// Optional content rating ceiling (e.g. `"PG"`).
    pub content_rating_ceiling: Option<String>,
    /// Epoch seconds creation timestamp.
    pub created_at: String,
}

/// Persisted enrolled device row stored in SQLite (`devices`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedDeviceRecord {
    /// Canonical 64-char hex device identifier.
    pub device_id: String,
    /// Hex-encoded Ed25519 signing public key.
    pub public_key_ed25519: String,
    /// Hex-encoded X25519 agreement public key.
    pub public_key_x25519: String,
    /// Human-verifiable `UMH-DEV-XXXX-XXXX-XXXX` fingerprint.
    pub visual_fingerprint: String,
    /// Friendly device label.
    pub device_name: String,
    /// Device role (`Client`, `StorageNode`, `RelayDaemon`).
    pub device_type: String,
    /// Owning account identifier.
    pub enrolled_by_account_id: Option<String>,
    /// Epoch seconds enrollment timestamp.
    pub enrolled_at: String,
    /// Epoch seconds last-seen timestamp.
    pub last_seen_at: String,
    /// Revocation flag (`0` or `1`).
    pub is_revoked: i64,
    /// JSON-serialized array of granted root IDs.
    pub granted_root_ids: String,
}

/// Persisted authentication session row stored in SQLite (`auth_sessions`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedSessionRecord {
    /// Unique session ID (`ses_...`).
    pub session_id: String,
    /// Owning account ID.
    pub account_id: String,
    /// Currently selected profile ID, if any.
    pub profile_id: Option<String>,
    /// Bound device ID.
    pub device_id: String,
    /// DB role string (`SuperAdmin`, `Admin`, `Member`, `Guest`).
    pub role: String,
    /// 32-byte BLAKE3 hash of current refresh token.
    pub current_refresh_token_hash: Vec<u8>,
    /// JSON array of hex-encoded historical refresh token hashes for reuse detection.
    pub historical_refresh_hashes_json: String,
    /// Rotation generation counter.
    pub generation: i64,
    /// Unix timestamp (seconds) created.
    pub created_at: i64,
    /// Unix timestamp (seconds) last active.
    pub last_active_at: i64,
    /// Unix timestamp (seconds) refresh token expiration.
    pub refresh_expires_at: i64,
}

/// Persisted revocation row stored in SQLite (`auth_revocations`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct PersistedRevocationRecord {
    /// Revocation target kind (`session`, `device`, `account`).
    pub kind: String,
    /// Revoked target ID.
    pub target_id: String,
    /// Unix timestamp (seconds) when revoked.
    pub revoked_at: i64,
}

/// Repository providing CRUD persistence for identity, sessions, devices, and revocations.
#[derive(Debug, Clone)]
pub struct IdentityRepository {
    db: SqliteDb,
}

impl IdentityRepository {
    /// Creates a new `IdentityRepository` backed by the provided `SqliteDb`.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Inserts or updates an account record.
    pub async fn upsert_account(&self, rec: &PersistedAccountRecord) -> Result<(), UMHError> {
        debug!(account_id = %rec.account_id, username = %rec.username, "Persisting account");
        sqlx::query(
            "INSERT INTO accounts (\
                account_id, username, password_hash, role, totp_secret_enc, mfa_enabled, is_active, created_at, updated_at\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(account_id) DO UPDATE SET \
                username = excluded.username, \
                password_hash = excluded.password_hash, \
                role = excluded.role, \
                totp_secret_enc = excluded.totp_secret_enc, \
                mfa_enabled = excluded.mfa_enabled, \
                is_active = excluded.is_active, \
                updated_at = excluded.updated_at;",
        )
        .bind(&rec.account_id)
        .bind(&rec.username)
        .bind(&rec.password_hash)
        .bind(&rec.role)
        .bind(&rec.totp_secret_enc)
        .bind(rec.mfa_enabled)
        .bind(rec.is_active)
        .bind(&rec.created_at)
        .bind(&rec.updated_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert account '{}': {e}", rec.account_id)))?;
        Ok(())
    }

    /// Updates an account's password hash and modification timestamp.
    pub async fn update_password_hash(
        &self,
        account_id: &str,
        password_hash: &str,
        updated_at: &str,
    ) -> Result<bool, UMHError> {
        let res = sqlx::query(
            "UPDATE accounts SET password_hash = ?, updated_at = ? WHERE account_id = ?;",
        )
        .bind(password_hash)
        .bind(updated_at)
        .bind(account_id)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!("Failed to update password for '{account_id}': {e}"))
        })?;
        Ok(res.rows_affected() > 0)
    }

    /// Lists all persisted accounts ordered by creation timestamp.
    pub async fn list_accounts(&self) -> Result<Vec<PersistedAccountRecord>, UMHError> {
        sqlx::query_as::<_, PersistedAccountRecord>(
            "SELECT account_id, username, password_hash, role, totp_secret_enc, mfa_enabled, is_active, created_at, updated_at \
             FROM accounts ORDER BY created_at ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list persisted accounts: {e}")))
    }

    /// Deletes an account along with its owned profiles and sessions.
    pub async fn delete_account(&self, account_id: &str) -> Result<bool, UMHError> {
        sqlx::query("DELETE FROM auth_sessions WHERE account_id = ?;")
            .bind(account_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!(
                    "Failed to delete sessions for account '{account_id}': {e}"
                ))
            })?;

        sqlx::query("DELETE FROM profiles WHERE account_id = ?;")
            .bind(account_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!(
                    "Failed to delete profiles for account '{account_id}': {e}"
                ))
            })?;

        let res = sqlx::query("DELETE FROM accounts WHERE account_id = ?;")
            .bind(account_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to delete account '{account_id}': {e}"))
            })?;
        Ok(res.rows_affected() > 0)
    }

    /// Deletes a persisted revocation entry (used when re-activating a suspended account).
    pub async fn delete_revocation(&self, kind: &str, target_id: &str) -> Result<bool, UMHError> {
        let res = sqlx::query("DELETE FROM auth_revocations WHERE kind = ? AND target_id = ?;")
            .bind(kind)
            .bind(target_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!(
                    "Failed to delete revocation ({kind}, {target_id}): {e}"
                ))
            })?;
        Ok(res.rows_affected() > 0)
    }

    /// Inserts or updates a household profile record.
    pub async fn upsert_profile(&self, rec: &PersistedProfileRecord) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO profiles (\
                profile_id, account_id, profile_name, is_kids, pin_hash, avatar_url, content_rating_ceiling, created_at\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(profile_id) DO UPDATE SET \
                profile_name = excluded.profile_name, \
                is_kids = excluded.is_kids, \
                pin_hash = excluded.pin_hash, \
                avatar_url = excluded.avatar_url, \
                content_rating_ceiling = excluded.content_rating_ceiling;",
        )
        .bind(&rec.profile_id)
        .bind(&rec.account_id)
        .bind(&rec.profile_name)
        .bind(rec.is_kids)
        .bind(&rec.pin_hash)
        .bind(&rec.avatar_url)
        .bind(&rec.content_rating_ceiling)
        .bind(&rec.created_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert profile '{}': {e}", rec.profile_id)))?;
        Ok(())
    }

    /// Lists all persisted profiles.
    pub async fn list_profiles(&self) -> Result<Vec<PersistedProfileRecord>, UMHError> {
        sqlx::query_as::<_, PersistedProfileRecord>(
            "SELECT profile_id, account_id, profile_name, is_kids, pin_hash, avatar_url, content_rating_ceiling, created_at \
             FROM profiles ORDER BY created_at ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list persisted profiles: {e}")))
    }

    /// Inserts or updates an enrolled device record.
    pub async fn upsert_device(&self, rec: &PersistedDeviceRecord) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO devices (\
                device_id, public_key_ed25519, public_key_x25519, visual_fingerprint, device_name, device_type, enrolled_by_account_id, enrolled_at, last_seen_at, is_revoked, granted_root_ids\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(device_id) DO UPDATE SET \
                device_name = excluded.device_name, \
                device_type = excluded.device_type, \
                enrolled_by_account_id = excluded.enrolled_by_account_id, \
                last_seen_at = excluded.last_seen_at, \
                is_revoked = excluded.is_revoked, \
                granted_root_ids = excluded.granted_root_ids;",
        )
        .bind(&rec.device_id)
        .bind(&rec.public_key_ed25519)
        .bind(&rec.public_key_x25519)
        .bind(&rec.visual_fingerprint)
        .bind(&rec.device_name)
        .bind(&rec.device_type)
        .bind(&rec.enrolled_by_account_id)
        .bind(&rec.enrolled_at)
        .bind(&rec.last_seen_at)
        .bind(rec.is_revoked)
        .bind(&rec.granted_root_ids)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert device '{}': {e}", rec.device_id)))?;
        Ok(())
    }

    /// Marks an enrolled device as revoked in SQLite.
    pub async fn mark_device_revoked(&self, device_id: &str) -> Result<bool, UMHError> {
        let res = sqlx::query("UPDATE devices SET is_revoked = 1 WHERE device_id = ?;")
            .bind(device_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to revoke device '{device_id}': {e}"))
            })?;
        Ok(res.rows_affected() > 0)
    }

    /// Updates `last_seen_at` on a device record.
    pub async fn update_device_last_seen(
        &self,
        device_id: &str,
        last_seen_at: &str,
    ) -> Result<bool, UMHError> {
        let res = sqlx::query("UPDATE devices SET last_seen_at = ? WHERE device_id = ?;")
            .bind(last_seen_at)
            .bind(device_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!(
                    "Failed to update device '{device_id}' last_seen: {e}"
                ))
            })?;
        Ok(res.rows_affected() > 0)
    }

    /// Lists all persisted devices.
    pub async fn list_devices(&self) -> Result<Vec<PersistedDeviceRecord>, UMHError> {
        sqlx::query_as::<_, PersistedDeviceRecord>(
            "SELECT device_id, public_key_ed25519, public_key_x25519, visual_fingerprint, device_name, device_type, enrolled_by_account_id, enrolled_at, last_seen_at, is_revoked, granted_root_ids \
             FROM devices ORDER BY enrolled_at ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list persisted devices: {e}")))
    }

    /// Inserts or updates an active refresh session record.
    pub async fn upsert_session(&self, rec: &PersistedSessionRecord) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO auth_sessions (\
                session_id, account_id, profile_id, device_id, role, current_refresh_token_hash, historical_refresh_hashes_json, generation, created_at, last_active_at, refresh_expires_at\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(session_id) DO UPDATE SET \
                profile_id = excluded.profile_id, \
                role = excluded.role, \
                current_refresh_token_hash = excluded.current_refresh_token_hash, \
                historical_refresh_hashes_json = excluded.historical_refresh_hashes_json, \
                generation = excluded.generation, \
                last_active_at = excluded.last_active_at, \
                refresh_expires_at = excluded.refresh_expires_at;",
        )
        .bind(&rec.session_id)
        .bind(&rec.account_id)
        .bind(&rec.profile_id)
        .bind(&rec.device_id)
        .bind(&rec.role)
        .bind(&rec.current_refresh_token_hash)
        .bind(&rec.historical_refresh_hashes_json)
        .bind(rec.generation)
        .bind(rec.created_at)
        .bind(rec.last_active_at)
        .bind(rec.refresh_expires_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to upsert session '{}': {e}", rec.session_id)))?;
        Ok(())
    }

    /// Deletes a persisted session by session ID.
    pub async fn delete_session(&self, session_id: &str) -> Result<bool, UMHError> {
        let res = sqlx::query("DELETE FROM auth_sessions WHERE session_id = ?;")
            .bind(session_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to delete session '{session_id}': {e}"))
            })?;
        Ok(res.rows_affected() > 0)
    }

    /// Deletes all persisted sessions bound to a device ID.
    pub async fn delete_sessions_for_device(&self, device_id: &str) -> Result<u64, UMHError> {
        let res = sqlx::query("DELETE FROM auth_sessions WHERE device_id = ?;")
            .bind(device_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!(
                    "Failed to delete sessions for device '{device_id}': {e}"
                ))
            })?;
        Ok(res.rows_affected())
    }

    /// Lists non-expired persisted sessions (`refresh_expires_at > now_secs`).
    pub async fn list_active_sessions(
        &self,
        now_secs: i64,
    ) -> Result<Vec<PersistedSessionRecord>, UMHError> {
        sqlx::query_as::<_, PersistedSessionRecord>(
            "SELECT session_id, account_id, profile_id, device_id, role, current_refresh_token_hash, historical_refresh_hashes_json, generation, created_at, last_active_at, refresh_expires_at \
             FROM auth_sessions WHERE refresh_expires_at > ? ORDER BY created_at ASC;",
        )
        .bind(now_secs)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list persisted sessions: {e}")))
    }

    /// Persists a revocation record idempotently.
    pub async fn insert_revocation(
        &self,
        kind: &str,
        target_id: &str,
        revoked_at: i64,
    ) -> Result<(), UMHError> {
        sqlx::query(
            "INSERT INTO auth_revocations (kind, target_id, revoked_at) VALUES (?, ?, ?) \
             ON CONFLICT(kind, target_id) DO NOTHING;",
        )
        .bind(kind)
        .bind(target_id)
        .bind(revoked_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!(
                "Failed to persist revocation ({kind}, {target_id}): {e}"
            ))
        })?;
        Ok(())
    }

    /// Lists all persisted revocations.
    pub async fn list_revocations(&self) -> Result<Vec<PersistedRevocationRecord>, UMHError> {
        sqlx::query_as::<_, PersistedRevocationRecord>(
            "SELECT kind, target_id, revoked_at FROM auth_revocations ORDER BY revoked_at ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list revocations: {e}")))
    }
}
