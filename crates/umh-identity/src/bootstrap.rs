//! Single-use cryptographic bootstrap engine for first-run setup (`FR-IAM-001`).

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use rand::{rngs::OsRng, RngCore};
use subtle::ConstantTimeEq;

use crate::{
    account::{Account, AccountRole},
    error::IdentityError,
};

/// Lifecycle state of the first-run bootstrap setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootstrapState {
    /// Initial setup is pending; a SuperAdmin has not been provisioned.
    Pending,
    /// Bootstrap setup has been completed; initial SuperAdmin is provisioned.
    Completed,
}

/// In-memory manager for the first-run cryptographic bootstrap token (`FR-IAM-001`).
#[derive(Debug, Clone)]
pub struct BootstrapManager {
    inner: Arc<Mutex<BootstrapManagerInner>>,
}

#[derive(Debug)]
struct BootstrapManagerInner {
    state: BootstrapState,
    token: Option<String>,
    created_at: u64,
}

impl Default for BootstrapManager {
    fn default() -> Self {
        Self::new()
    }
}

impl BootstrapManager {
    /// Creates a new `BootstrapManager` in pending state with a freshly generated 256-bit token.
    pub fn new() -> Self {
        let token = Self::generate_token();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        Self {
            inner: Arc::new(Mutex::new(BootstrapManagerInner {
                state: BootstrapState::Pending,
                token: Some(token),
                created_at: now,
            })),
        }
    }

    /// Creates a `BootstrapManager` in the already completed state (e.g. when database already has accounts).
    pub fn completed() -> Self {
        Self {
            inner: Arc::new(Mutex::new(BootstrapManagerInner {
                state: BootstrapState::Completed,
                token: None,
                created_at: 0,
            })),
        }
    }

    /// Generates a 256-bit (32 bytes) CSPRNG token formatted as a 64-character hex string.
    pub fn generate_token() -> String {
        let mut buf = [0u8; 32];
        OsRng.fill_bytes(&mut buf);
        hex::encode(buf)
    }

    /// Checks whether the bootstrap setup is currently pending.
    pub fn is_pending(&self) -> bool {
        self.inner
            .lock()
            .map(|i| i.state == BootstrapState::Pending)
            .unwrap_or(false)
    }

    /// Marks bootstrap completed and wipes any pending in-memory token (e.g. after DB hydration).
    pub fn mark_completed(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.state = BootstrapState::Completed;
            inner.token = None;
        }
    }

    /// Verifies that bootstrap is pending and the supplied token matches without consuming it.
    pub fn verify_token(&self, token: &str) -> Result<(), IdentityError> {
        let inner = self
            .inner
            .lock()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        if inner.state == BootstrapState::Completed {
            return Err(IdentityError::BootstrapAlreadyCompleted);
        }

        let expected_token = inner
            .token
            .as_ref()
            .ok_or(IdentityError::BootstrapAlreadyCompleted)?;

        let token_bytes = token.as_bytes();
        let expected_bytes = expected_token.as_bytes();
        if token_bytes.len() != expected_bytes.len()
            || token_bytes.ct_eq(expected_bytes).unwrap_u8() != 1
        {
            return Err(IdentityError::InvalidBootstrapToken);
        }

        Ok(())
    }

    /// Returns the active bootstrap token if setup is still pending.
    pub fn get_token(&self) -> Option<String> {
        self.inner.lock().ok().and_then(|i| {
            if i.state == BootstrapState::Pending {
                i.token.clone()
            } else {
                None
            }
        })
    }

    /// Returns the Unix timestamp when the bootstrap manager was initialized.
    pub fn created_at(&self) -> u64 {
        self.inner.lock().map(|i| i.created_at).unwrap_or(0)
    }

    /// Checks if a client IP address is a loopback/localhost address.
    pub fn is_localhost_ip(ip: &IpAddr) -> bool {
        match ip {
            IpAddr::V4(v4) => v4.is_loopback() || *v4 == Ipv4Addr::new(127, 0, 0, 1),
            IpAddr::V6(v6) => v6.is_loopback() || *v6 == Ipv6Addr::LOCALHOST,
        }
    }

    /// Redeems the setup token to provision the initial `SuperAdmin` account (`FR-IAM-001`).
    ///
    /// Upon successful redemption, the bootstrap manager transitions permanently to `Completed`,
    /// securely clears the bootstrap token from memory, and returns the new `SuperAdmin` account.
    pub fn redeem(
        &self,
        token: &str,
        username: &str,
        password_hash: &str,
    ) -> Result<Account, IdentityError> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        if inner.state == BootstrapState::Completed {
            return Err(IdentityError::BootstrapAlreadyCompleted);
        }

        let expected_token = inner
            .token
            .as_ref()
            .ok_or(IdentityError::BootstrapAlreadyCompleted)?;

        // Constant-time token verification
        let token_bytes = token.as_bytes();
        let expected_bytes = expected_token.as_bytes();
        if token_bytes.len() != expected_bytes.len()
            || token_bytes.ct_eq(expected_bytes).unwrap_u8() != 1
        {
            return Err(IdentityError::InvalidBootstrapToken);
        }

        // Validate username
        let trimmed_username = username.trim();
        if trimmed_username.is_empty() || trimmed_username.len() < 3 {
            return Err(IdentityError::InvalidCredentials);
        }

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        // Account ID is blake3 hash of username + timestamp
        let account_id = format!(
            "acc_{}",
            &hex::encode(blake3::hash(format!("{trimmed_username}:{now}").as_bytes()).as_bytes())
                [..16]
        );

        let account = Account::new(
            account_id,
            trimmed_username,
            password_hash,
            AccountRole::SuperAdmin,
            now,
        );

        // Permanently transition to Completed and wipe token
        inner.state = BootstrapState::Completed;
        inner.token = None;

        Ok(account)
    }
}
