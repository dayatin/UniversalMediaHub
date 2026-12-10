//! In-memory account and profile manager with Argon2id credential verification (`FR-IAM-001`..`004`).

use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    account::{Account, AccountRole, AccountStatus, Profile},
    error::IdentityError,
    password::{validate_password_strength, verify_password, verify_pin, PasswordHasherConfig},
};

/// High-level identity manager managing user accounts, profiles, and authentication.
#[derive(Debug, Clone)]
pub struct AccountManager {
    accounts: Arc<RwLock<HashMap<String, Account>>>,
    username_index: Arc<RwLock<HashMap<String, String>>>,
    profiles: Arc<RwLock<HashMap<String, Profile>>>,
    hasher_config: PasswordHasherConfig,
}

impl Default for AccountManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AccountManager {
    /// Creates a new empty `AccountManager` using production Argon2id parameters.
    pub fn new() -> Self {
        Self::with_config(PasswordHasherConfig::default())
    }

    /// Creates a new `AccountManager` with test-tailored hasher configuration.
    pub fn fast_test() -> Self {
        Self::with_config(PasswordHasherConfig::fast_test())
    }

    /// Creates an `AccountManager` with custom password hasher configuration.
    pub fn with_config(hasher_config: PasswordHasherConfig) -> Self {
        Self {
            accounts: Arc::new(RwLock::new(HashMap::new())),
            username_index: Arc::new(RwLock::new(HashMap::new())),
            profiles: Arc::new(RwLock::new(HashMap::new())),
            hasher_config,
        }
    }

    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// Registers a new account with a plaintext password.
    pub fn create_account(
        &self,
        username: &str,
        password: &str,
        role: AccountRole,
    ) -> Result<Account, IdentityError> {
        let username_clean = username.trim().to_lowercase();
        if username_clean.len() < 3 {
            return Err(IdentityError::InvalidCredentials);
        }

        validate_password_strength(password)?;

        let mut username_idx = self
            .username_index
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        if username_idx.contains_key(&username_clean) {
            return Err(IdentityError::InvalidCredentials);
        }

        let password_hash =
            crate::password::hash_password_with_config(password, &self.hasher_config)?;
        let now = Self::now_secs();
        let account_id = format!(
            "acc_{}",
            &hex::encode(blake3::hash(format!("{username_clean}:{now}").as_bytes()).as_bytes())
                [..16]
        );

        let account = Account::new(
            account_id.clone(),
            username_clean.clone(),
            password_hash,
            role,
            now,
        );

        let mut accounts = self
            .accounts
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        username_idx.insert(username_clean, account_id.clone());
        accounts.insert(account_id.clone(), account.clone());

        Ok(account)
    }

    /// Inserts a pre-created account directly (e.g. from bootstrap redemption).
    pub fn insert_account(&self, account: Account) -> Result<(), IdentityError> {
        let username_clean = account.username.to_lowercase();
        let mut username_idx = self
            .username_index
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        let mut accounts = self
            .accounts
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        username_idx.insert(username_clean, account.id.clone());
        accounts.insert(account.id.clone(), account);
        Ok(())
    }

    /// Authenticates a user with username and password, returning the authenticated account.
    pub fn authenticate(&self, username: &str, password: &str) -> Result<Account, IdentityError> {
        let username_clean = username.trim().to_lowercase();

        let account_id = {
            let username_idx = self
                .username_index
                .read()
                .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
            username_idx
                .get(&username_clean)
                .cloned()
                .ok_or(IdentityError::InvalidCredentials)?
        };

        let account = {
            let accounts = self
                .accounts
                .read()
                .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
            accounts
                .get(&account_id)
                .cloned()
                .ok_or(IdentityError::InvalidCredentials)?
        };

        if !account.status.is_active() {
            return Err(IdentityError::AccountSuspended);
        }

        let is_valid = verify_password(password, &account.password_hash)?;
        if !is_valid {
            return Err(IdentityError::InvalidCredentials);
        }

        Ok(account)
    }

    /// Retrieves an account by unique ID.
    pub fn get_account(&self, id: &str) -> Option<Account> {
        self.accounts.read().ok().and_then(|a| a.get(id).cloned())
    }

    /// Retrieves an account by username.
    pub fn get_account_by_username(&self, username: &str) -> Option<Account> {
        let username_clean = username.trim().to_lowercase();
        let id = self
            .username_index
            .read()
            .ok()
            .and_then(|idx| idx.get(&username_clean).cloned())?;
        self.get_account(&id)
    }

    /// Updates an account password after validating current password.
    pub fn change_password(
        &self,
        account_id: &str,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), IdentityError> {
        validate_password_strength(new_password)?;

        let mut accounts = self
            .accounts
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        let account = accounts
            .get_mut(account_id)
            .ok_or_else(|| IdentityError::AccountNotFound(account_id.to_string()))?;

        if !verify_password(current_password, &account.password_hash)? {
            return Err(IdentityError::InvalidCredentials);
        }

        account.password_hash =
            crate::password::hash_password_with_config(new_password, &self.hasher_config)?;
        account.updated_at = Self::now_secs();
        Ok(())
    }

    /// Creates a user profile under an existing account (`FR-IAM-002`).
    pub fn create_profile(
        &self,
        account_id: &str,
        name: &str,
        is_kids: bool,
        pin: Option<&str>,
    ) -> Result<Profile, IdentityError> {
        // Ensure account exists
        if self.get_account(account_id).is_none() {
            return Err(IdentityError::AccountNotFound(account_id.to_string()));
        }

        let pin_hash = if let Some(p) = pin {
            Some(crate::password::hash_pin_with_config(
                p,
                &self.hasher_config,
            )?)
        } else {
            None
        };

        let now = Self::now_secs();
        let profile_id = format!(
            "prof_{}",
            &hex::encode(blake3::hash(format!("{account_id}:{name}:{now}").as_bytes()).as_bytes())
                [..16]
        );

        let mut profile = Profile::new(profile_id.clone(), account_id, name, is_kids, now);
        profile.pin_hash = pin_hash;

        let mut profiles = self
            .profiles
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        profiles.insert(profile_id, profile.clone());

        Ok(profile)
    }

    /// Inserts an already-constructed profile directly (e.g. during SQLite DB hydration).
    pub fn insert_profile(&self, profile: Profile) -> Result<(), IdentityError> {
        let mut profiles = self
            .profiles
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        profiles.insert(profile.id.clone(), profile);
        Ok(())
    }

    /// Verifies a profile's lock PIN.
    pub fn verify_profile_pin(&self, profile_id: &str, pin: &str) -> Result<bool, IdentityError> {
        let profiles = self
            .profiles
            .read()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        let profile = profiles
            .get(profile_id)
            .ok_or_else(|| IdentityError::ProfileNotFound(profile_id.to_string()))?;

        match &profile.pin_hash {
            Some(hash) => verify_pin(pin, hash),
            None => Ok(true), // No PIN required
        }
    }

    /// Lists all profiles belonging to an account.
    pub fn list_profiles(&self, account_id: &str) -> Vec<Profile> {
        self.profiles
            .read()
            .map(|p| {
                p.values()
                    .filter(|prof| prof.account_id == account_id)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Retrieves a single profile by profile ID.
    pub fn get_profile(&self, profile_id: &str) -> Option<Profile> {
        self.profiles
            .read()
            .ok()
            .and_then(|p| p.get(profile_id).cloned())
    }

    /// Returns the total count of registered accounts.
    pub fn account_count(&self) -> usize {
        self.accounts.read().map(|a| a.len()).unwrap_or_default()
    }

    /// Lists all registered accounts ordered by creation timestamp, then username.
    pub fn list_accounts(&self) -> Vec<Account> {
        let mut list: Vec<Account> = self
            .accounts
            .read()
            .map(|a| a.values().cloned().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.username.cmp(&b.username))
        });
        list
    }

    /// Counts active `SuperAdmin` accounts.
    pub fn count_active_super_admins(&self) -> usize {
        self.accounts
            .read()
            .map(|a| {
                a.values()
                    .filter(|acc| {
                        acc.role == AccountRole::SuperAdmin && acc.status == AccountStatus::Active
                    })
                    .count()
            })
            .unwrap_or(0)
    }

    /// Updates an account's RBAC role and/or status while protecting the last active SuperAdmin.
    pub fn update_account(
        &self,
        account_id: &str,
        role: Option<AccountRole>,
        status: Option<AccountStatus>,
    ) -> Result<Account, IdentityError> {
        let mut accounts = self
            .accounts
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        let active_super_admins = accounts
            .values()
            .filter(|a| a.role == AccountRole::SuperAdmin && a.status == AccountStatus::Active)
            .count();

        let account = accounts
            .get_mut(account_id)
            .ok_or_else(|| IdentityError::AccountNotFound(account_id.to_string()))?;

        let was_active_super =
            account.role == AccountRole::SuperAdmin && account.status == AccountStatus::Active;
        let next_role = role.unwrap_or(account.role);
        let next_status = status.unwrap_or(account.status);
        let will_remain_active_super =
            next_role == AccountRole::SuperAdmin && next_status == AccountStatus::Active;

        if was_active_super && !will_remain_active_super && active_super_admins <= 1 {
            return Err(IdentityError::CannotModifyLastSuperAdmin);
        }

        account.role = next_role;
        account.status = next_status;
        account.updated_at = Self::now_secs();
        Ok(account.clone())
    }

    /// Administrative password reset executed by a SuperAdmin (bypasses current-password check).
    pub fn admin_reset_password(
        &self,
        account_id: &str,
        new_password: &str,
    ) -> Result<Account, IdentityError> {
        validate_password_strength(new_password)?;
        let password_hash =
            crate::password::hash_password_with_config(new_password, &self.hasher_config)?;

        let mut accounts = self
            .accounts
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        let account = accounts
            .get_mut(account_id)
            .ok_or_else(|| IdentityError::AccountNotFound(account_id.to_string()))?;

        account.password_hash = password_hash;
        account.updated_at = Self::now_secs();
        Ok(account.clone())
    }

    /// Deletes an account and its owned profiles while protecting the last active SuperAdmin.
    pub fn delete_account(&self, account_id: &str) -> Result<Account, IdentityError> {
        let mut username_idx = self
            .username_index
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        let mut accounts = self
            .accounts
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;
        let mut profiles = self
            .profiles
            .write()
            .map_err(|e| IdentityError::CryptoError(e.to_string()))?;

        let active_super_admins = accounts
            .values()
            .filter(|a| a.role == AccountRole::SuperAdmin && a.status == AccountStatus::Active)
            .count();

        let existing = accounts
            .get(account_id)
            .ok_or_else(|| IdentityError::AccountNotFound(account_id.to_string()))?;

        if existing.role == AccountRole::SuperAdmin
            && existing.status == AccountStatus::Active
            && active_super_admins <= 1
        {
            return Err(IdentityError::CannotModifyLastSuperAdmin);
        }

        let removed = accounts
            .remove(account_id)
            .ok_or_else(|| IdentityError::AccountNotFound(account_id.to_string()))?;
        username_idx.remove(&removed.username.trim().to_lowercase());
        profiles.retain(|_, p| p.account_id != account_id);
        Ok(removed)
    }
}
