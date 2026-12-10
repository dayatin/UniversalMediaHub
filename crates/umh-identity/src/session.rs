//! Device-bound dual-token session management and instant revocation (`FR-IAM-009`, `NFR-SEC-003`).

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};

use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

use crate::{account::AccountRole, error::IdentityError};

/// Default Access Token Time-to-Live: 15 minutes (900 seconds) per `FR-IAM-009`.
pub const DEFAULT_ACCESS_TOKEN_TTL_SECS: u64 = 15 * 60;

/// Default Refresh Token Time-to-Live: 30 days (2,592,000 seconds) per `FR-IAM-009`.
pub const DEFAULT_REFRESH_TOKEN_TTL_SECS: u64 = 30 * 24 * 60 * 60;

/// Claims embedded in a signed Access Token (`FR-IAM-009`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionClaims {
    /// Unique session identifier.
    pub session_id: String,
    /// Authenticated account ID.
    pub account_id: String,
    /// Currently active profile ID under the account, if selected.
    pub profile_id: Option<String>,
    /// Unique device ID bound to this session (`FR-IAM-005`).
    pub device_id: String,
    /// Global RBAC role granted in this session (`FR-IAM-008`).
    pub role: AccountRole,
    /// Generation counter for refresh token rotation detection.
    pub generation: u64,
    /// Unix timestamp (seconds) when this token was issued.
    pub issued_at: u64,
    /// Unix timestamp (seconds) when this token expires.
    pub expires_at: u64,
}

impl SessionClaims {
    /// Returns true if this token has expired based on current Unix timestamp.
    pub fn is_expired(&self, now: u64) -> bool {
        now >= self.expires_at
    }
}

/// Token pair returned upon successful authentication or refresh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenPair {
    /// Bearer access token string (`<payload_hex>.<signature_hex>`).
    pub access_token: String,
    /// Secret refresh token string (256-bit random hex).
    pub refresh_token: String,
    /// Token type identifier ("Bearer").
    pub token_type: String,
    /// Lifetime of access token in seconds.
    pub expires_in: u64,
    /// Authenticated session ID.
    pub session_id: String,
    /// Bound device ID.
    pub device_id: String,
    /// Active account ID.
    pub account_id: String,
    /// Active profile ID if selected.
    pub profile_id: Option<String>,
    /// Granted account role.
    pub role: AccountRole,
}

/// Public information about an active session for UI inspection (`FR-IAM-009`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    /// Unique session identifier.
    pub session_id: String,
    /// Account ID.
    pub account_id: String,
    /// Selected profile ID.
    pub profile_id: Option<String>,
    /// Bound device ID.
    pub device_id: String,
    /// Assigned role.
    pub role: AccountRole,
    /// Creation timestamp (Unix seconds).
    pub created_at: u64,
    /// Last activity timestamp (Unix seconds).
    pub last_active_at: u64,
    /// Refresh token expiry timestamp (Unix seconds).
    pub expires_at: u64,
}

/// Internal session record held by the `SessionTokenManager`.
#[derive(Debug, Clone)]
struct ActiveSessionRecord {
    session_id: String,
    account_id: String,
    profile_id: Option<String>,
    device_id: String,
    role: AccountRole,
    /// BLAKE3 hash of the active refresh token.
    current_refresh_token_hash: [u8; 32],
    /// BLAKE3 hashes of previously rotated refresh tokens in this session (for reuse detection).
    historical_refresh_hashes: HashSet<[u8; 32]>,
    generation: u64,
    created_at: u64,
    last_active_at: u64,
    refresh_expires_at: u64,
}

/// In-memory fast revocation index achieving sub-second revocation SLA (`NFR-SEC-003`).
#[derive(Debug, Default)]
struct RevocationIndex {
    revoked_sessions: HashSet<String>,
    revoked_devices: HashSet<String>,
    revoked_accounts: HashSet<String>,
}

/// Serializable snapshot of an active session for durable storage hydration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedSessionSnapshot {
    /// Unique session identifier.
    pub session_id: String,
    /// Authenticated account ID.
    pub account_id: String,
    /// Active profile ID, if selected.
    pub profile_id: Option<String>,
    /// Bound device ID.
    pub device_id: String,
    /// Assigned RBAC role.
    pub role: AccountRole,
    /// BLAKE3 hash of the current refresh token.
    pub current_refresh_token_hash: [u8; 32],
    /// Historical rotated refresh token hashes for reuse detection.
    pub historical_refresh_hashes: Vec<[u8; 32]>,
    /// Current token generation counter.
    pub generation: u64,
    /// Creation timestamp (Unix seconds).
    pub created_at: u64,
    /// Last active timestamp (Unix seconds).
    pub last_active_at: u64,
    /// Refresh token expiry timestamp (Unix seconds).
    pub refresh_expires_at: u64,
}

/// Thread-safe manager for device-bound tokens, refresh rotation, and instant revocation.
#[derive(Debug)]
pub struct SessionTokenManager {
    /// 256-bit symmetric key used for HMAC-BLAKE3 access token signing.
    signing_key: [u8; 32],
    access_token_ttl: u64,
    refresh_token_ttl: u64,
    sessions: Arc<RwLock<HashMap<String, ActiveSessionRecord>>>,
    revocations: Arc<RwLock<RevocationIndex>>,
}

impl Default for SessionTokenManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionTokenManager {
    /// Creates a new `SessionTokenManager` with a random 256-bit signing key.
    pub fn new() -> Self {
        let mut key = [0u8; 32];
        OsRng.fill_bytes(&mut key);
        Self::with_key(key)
    }

    /// Creates a new `SessionTokenManager` with a designated 256-bit signing key.
    pub fn with_key(signing_key: [u8; 32]) -> Self {
        Self {
            signing_key,
            access_token_ttl: DEFAULT_ACCESS_TOKEN_TTL_SECS,
            refresh_token_ttl: DEFAULT_REFRESH_TOKEN_TTL_SECS,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            revocations: Arc::new(RwLock::new(RevocationIndex::default())),
        }
    }

    /// Configures custom token lifetimes (for testing or policy adjustments).
    pub fn with_ttl(mut self, access_ttl: u64, refresh_ttl: u64) -> Self {
        self.access_token_ttl = access_ttl;
        self.refresh_token_ttl = refresh_ttl;
        self
    }

    /// Current timestamp helper.
    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// Generates a random 256-bit token formatted as hex.
    fn generate_random_token() -> String {
        let mut buf = [0u8; 32];
        OsRng.fill_bytes(&mut buf);
        hex::encode(buf)
    }

    /// Signs session claims into an access token string.
    fn sign_claims(&self, claims: &SessionClaims) -> Result<String, IdentityError> {
        let json_bytes = serde_json::to_vec(claims)
            .map_err(|e| IdentityError::CryptoError(format!("Serialization error: {e}")))?;
        let payload_hex = hex::encode(&json_bytes);
        let mac = blake3::keyed_hash(&self.signing_key, payload_hex.as_bytes());
        let signature_hex = hex::encode(mac.as_bytes());
        Ok(format!("{payload_hex}.{signature_hex}"))
    }

    /// Creates a new authenticated session and returns an initial access + refresh token pair.
    pub fn create_session(
        &self,
        account_id: impl Into<String>,
        profile_id: Option<String>,
        device_id: impl Into<String>,
        role: AccountRole,
    ) -> Result<TokenPair, IdentityError> {
        let account_id = account_id.into();
        let device_id = device_id.into();
        let now = Self::now_secs();
        let session_id = format!("ses_{}", &Self::generate_random_token()[..16]);
        let refresh_token = Self::generate_random_token();
        let refresh_hash = blake3::hash(refresh_token.as_bytes());

        let claims = SessionClaims {
            session_id: session_id.clone(),
            account_id: account_id.clone(),
            profile_id: profile_id.clone(),
            device_id: device_id.clone(),
            role,
            generation: 1,
            issued_at: now,
            expires_at: now + self.access_token_ttl,
        };

        let access_token = self.sign_claims(&claims)?;

        let session_record = ActiveSessionRecord {
            session_id: session_id.clone(),
            account_id: account_id.clone(),
            profile_id: profile_id.clone(),
            device_id: device_id.clone(),
            role,
            current_refresh_token_hash: *refresh_hash.as_bytes(),
            historical_refresh_hashes: HashSet::new(),
            generation: 1,
            created_at: now,
            last_active_at: now,
            refresh_expires_at: now + self.refresh_token_ttl,
        };

        {
            let mut lock = self
                .sessions
                .write()
                .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
            lock.insert(session_id.clone(), session_record);
        }

        Ok(TokenPair {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.access_token_ttl,
            session_id,
            device_id,
            account_id,
            profile_id,
            role,
        })
    }

    /// Verifies and decodes an access token string, checking cryptographic signature, expiry, and revocation.
    pub fn verify_access_token(&self, token_str: &str) -> Result<SessionClaims, IdentityError> {
        let (payload_hex, signature_hex) = token_str
            .split_once('.')
            .ok_or_else(|| IdentityError::InvalidToken("Malformed token format".to_string()))?;

        // 1. Verify cryptographic MAC in constant time
        let expected_mac = blake3::keyed_hash(&self.signing_key, payload_hex.as_bytes());
        let provided_sig_bytes = hex::decode(signature_hex)
            .map_err(|_| IdentityError::InvalidToken("Invalid signature hex".to_string()))?;

        if expected_mac
            .as_bytes()
            .ct_eq(&provided_sig_bytes)
            .unwrap_u8()
            != 1
        {
            return Err(IdentityError::InvalidToken(
                "Signature mismatch".to_string(),
            ));
        }

        // 2. Deserialize claims
        let json_bytes = hex::decode(payload_hex)
            .map_err(|_| IdentityError::InvalidToken("Invalid payload hex".to_string()))?;
        let claims: SessionClaims = serde_json::from_slice(&json_bytes)
            .map_err(|e| IdentityError::InvalidToken(format!("JSON error: {e}")))?;

        // 3. Expiry check
        let now = Self::now_secs();
        if claims.is_expired(now) {
            return Err(IdentityError::TokenExpired);
        }

        // 4. Instant Revocation check
        if self.is_revoked(&claims)? {
            return Err(IdentityError::TokenRevoked);
        }

        Ok(claims)
    }

    /// Rotates a refresh token, issuing a new access token and fresh refresh token (`FR-IAM-009`).
    ///
    /// If an already-rotated or invalid refresh token is used, reuse detection automatically
    /// terminates the entire session to defend against stolen credential replay.
    pub fn refresh_session(
        &self,
        session_id: &str,
        refresh_token: &str,
        device_id: &str,
    ) -> Result<TokenPair, IdentityError> {
        let now = Self::now_secs();
        let provided_hash = *blake3::hash(refresh_token.as_bytes()).as_bytes();

        let mut sessions_lock = self
            .sessions
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        let record = sessions_lock
            .get_mut(session_id)
            .ok_or(IdentityError::InvalidRefreshToken)?;

        // Device binding verification
        if record.device_id != device_id {
            return Err(IdentityError::DeviceMismatch);
        }

        // Expiry check
        if now >= record.refresh_expires_at {
            sessions_lock.remove(session_id);
            return Err(IdentityError::InvalidRefreshToken);
        }

        // Check for reuse of previous refresh tokens (token theft trigger!)
        if record.historical_refresh_hashes.contains(&provided_hash) {
            // Immediate security invalidation of the entire session!
            sessions_lock.remove(session_id);
            self.revoke_session_internal(session_id)?;
            return Err(IdentityError::RefreshTokenReused);
        }

        // Constant-time check of current refresh token
        if record
            .current_refresh_token_hash
            .ct_eq(&provided_hash)
            .unwrap_u8()
            != 1
        {
            return Err(IdentityError::InvalidRefreshToken);
        }

        // Rotate tokens
        record
            .historical_refresh_hashes
            .insert(record.current_refresh_token_hash);
        let new_refresh_token = Self::generate_random_token();
        let new_refresh_hash = *blake3::hash(new_refresh_token.as_bytes()).as_bytes();
        record.current_refresh_token_hash = new_refresh_hash;
        record.generation += 1;
        record.last_active_at = now;
        record.refresh_expires_at = now + self.refresh_token_ttl;

        let claims = SessionClaims {
            session_id: record.session_id.clone(),
            account_id: record.account_id.clone(),
            profile_id: record.profile_id.clone(),
            device_id: record.device_id.clone(),
            role: record.role,
            generation: record.generation,
            issued_at: now,
            expires_at: now + self.access_token_ttl,
        };

        let access_token = self.sign_claims(&claims)?;

        Ok(TokenPair {
            access_token,
            refresh_token: new_refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.access_token_ttl,
            session_id: record.session_id.clone(),
            device_id: record.device_id.clone(),
            account_id: record.account_id.clone(),
            profile_id: record.profile_id.clone(),
            role: record.role,
        })
    }

    /// Selects or switches the active user profile within an active session.
    pub fn switch_profile(
        &self,
        session_id: &str,
        profile_id: Option<String>,
    ) -> Result<TokenPair, IdentityError> {
        let now = Self::now_secs();
        let mut sessions_lock = self
            .sessions
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        let record = sessions_lock
            .get_mut(session_id)
            .ok_or(IdentityError::InvalidRefreshToken)?;

        record.profile_id = profile_id.clone();
        record.generation += 1;
        record.last_active_at = now;

        let new_refresh_token = Self::generate_random_token();
        record.current_refresh_token_hash = *blake3::hash(new_refresh_token.as_bytes()).as_bytes();

        let claims = SessionClaims {
            session_id: record.session_id.clone(),
            account_id: record.account_id.clone(),
            profile_id: record.profile_id.clone(),
            device_id: record.device_id.clone(),
            role: record.role,
            generation: record.generation,
            issued_at: now,
            expires_at: now + self.access_token_ttl,
        };

        let access_token = self.sign_claims(&claims)?;

        Ok(TokenPair {
            access_token,
            refresh_token: new_refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.access_token_ttl,
            session_id: record.session_id.clone(),
            device_id: record.device_id.clone(),
            account_id: record.account_id.clone(),
            profile_id,
            role: record.role,
        })
    }

    /// Checks if a session or device or account is in the revocation index.
    pub fn is_revoked(&self, claims: &SessionClaims) -> Result<bool, IdentityError> {
        let rev_lock = self
            .revocations
            .read()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        if rev_lock.revoked_sessions.contains(&claims.session_id) {
            return Ok(true);
        }
        if rev_lock.revoked_devices.contains(&claims.device_id) {
            return Ok(true);
        }
        if rev_lock.revoked_accounts.contains(&claims.account_id) {
            return Ok(true);
        }

        Ok(false)
    }

    /// Internal revocation helper without holding external locks.
    fn revoke_session_internal(&self, session_id: &str) -> Result<(), IdentityError> {
        let mut rev_lock = self
            .revocations
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        rev_lock.revoked_sessions.insert(session_id.to_string());
        Ok(())
    }

    /// Instantly revokes an active session by session ID (`NFR-SEC-003`).
    pub fn revoke_session(&self, session_id: &str) -> Result<(), IdentityError> {
        {
            let mut sessions_lock = self
                .sessions
                .write()
                .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
            sessions_lock.remove(session_id);
        }
        self.revoke_session_internal(session_id)
    }

    /// Instantly revokes all sessions belonging to a specific device (`FR-IAM-007`).
    pub fn revoke_device(&self, device_id: &str) -> Result<(), IdentityError> {
        {
            let mut sessions_lock = self
                .sessions
                .write()
                .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
            sessions_lock.retain(|_, s| s.device_id != device_id);
        }
        let mut rev_lock = self
            .revocations
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        rev_lock.revoked_devices.insert(device_id.to_string());
        Ok(())
    }

    /// Instantly revokes all sessions belonging to an account (`FR-IAM-009`).
    pub fn revoke_account(&self, account_id: &str) -> Result<(), IdentityError> {
        {
            let mut sessions_lock = self
                .sessions
                .write()
                .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
            sessions_lock.retain(|_, s| s.account_id != account_id);
        }
        let mut rev_lock = self
            .revocations
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        rev_lock.revoked_accounts.insert(account_id.to_string());
        Ok(())
    }

    /// Clears an account-level revocation flag (e.g. when a suspended account is reactivated).
    pub fn unrevoke_account(&self, account_id: &str) -> Result<(), IdentityError> {
        let mut rev_lock = self
            .revocations
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        rev_lock.revoked_accounts.remove(account_id);
        Ok(())
    }

    /// Returns the total count of active sessions.
    pub fn active_session_count(&self) -> usize {
        self.sessions.read().map(|s| s.len()).unwrap_or_default()
    }

    /// Lists active session information for a given account (`FR-IAM-009`).
    pub fn list_active_sessions_for_account(&self, account_id: &str) -> Vec<SessionInfo> {
        let lock = match self.sessions.read() {
            Ok(l) => l,
            Err(_) => return Vec::new(),
        };

        lock.values()
            .filter(|s| s.account_id == account_id)
            .map(|s| SessionInfo {
                session_id: s.session_id.clone(),
                account_id: s.account_id.clone(),
                profile_id: s.profile_id.clone(),
                device_id: s.device_id.clone(),
                role: s.role,
                created_at: s.created_at,
                last_active_at: s.last_active_at,
                expires_at: s.refresh_expires_at,
            })
            .collect()
    }

    /// Exports an active session record snapshot for SQLite persistence.
    pub fn get_session_snapshot(&self, session_id: &str) -> Option<PersistedSessionSnapshot> {
        let lock = self.sessions.read().ok()?;
        let rec = lock.get(session_id)?;
        Some(PersistedSessionSnapshot {
            session_id: rec.session_id.clone(),
            account_id: rec.account_id.clone(),
            profile_id: rec.profile_id.clone(),
            device_id: rec.device_id.clone(),
            role: rec.role,
            current_refresh_token_hash: rec.current_refresh_token_hash,
            historical_refresh_hashes: rec.historical_refresh_hashes.iter().copied().collect(),
            generation: rec.generation,
            created_at: rec.created_at,
            last_active_at: rec.last_active_at,
            refresh_expires_at: rec.refresh_expires_at,
        })
    }

    /// Hydrates active sessions and persisted revocations from durable storage on boot.
    pub fn hydrate(
        &self,
        sessions: Vec<PersistedSessionSnapshot>,
        revoked_sessions: Vec<String>,
        revoked_devices: Vec<String>,
        revoked_accounts: Vec<String>,
    ) -> Result<(), IdentityError> {
        let now = Self::now_secs();
        {
            let mut rev_lock = self
                .revocations
                .write()
                .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
            for s in revoked_sessions {
                rev_lock.revoked_sessions.insert(s);
            }
            for d in revoked_devices {
                rev_lock.revoked_devices.insert(d);
            }
            for a in revoked_accounts {
                rev_lock.revoked_accounts.insert(a);
            }
        }

        let mut sessions_lock = self
            .sessions
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        for snap in sessions {
            if snap.refresh_expires_at <= now {
                continue;
            }
            sessions_lock.insert(
                snap.session_id.clone(),
                ActiveSessionRecord {
                    session_id: snap.session_id,
                    account_id: snap.account_id,
                    profile_id: snap.profile_id,
                    device_id: snap.device_id,
                    role: snap.role,
                    current_refresh_token_hash: snap.current_refresh_token_hash,
                    historical_refresh_hashes: snap.historical_refresh_hashes.into_iter().collect(),
                    generation: snap.generation,
                    created_at: snap.created_at,
                    last_active_at: snap.last_active_at,
                    refresh_expires_at: snap.refresh_expires_at,
                },
            );
        }
        Ok(())
    }
}
