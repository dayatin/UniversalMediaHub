//! Account and Profile domain entities (`FR-IAM-001`, `FR-IAM-002`, `FR-IAM-008`).

use serde::{Deserialize, Serialize};

/// Global account roles enforcing Two-Tier Role-Based Access Control (`FR-IAM-008`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum AccountRole {
    /// Guest user with restricted, read-only access to specifically granted items.
    GuestUser = 0,
    /// Standard household member; streams media, browses granted storage roots.
    #[default]
    StandardUser = 1,
    /// Administrator for specific storage nodes; manages owned hosts and device pairings.
    HostAdmin = 2,
    /// Super administrator with full unrestricted access to Hub settings, users, and all roots.
    SuperAdmin = 3,
}

impl AccountRole {
    /// Returns true if the role has administrative privileges on the hub.
    pub fn is_admin(&self) -> bool {
        matches!(self, AccountRole::SuperAdmin | AccountRole::HostAdmin)
    }

    /// Returns true if the role can configure Hub-wide settings, user accounts, and plugins.
    pub fn can_manage_hub(&self) -> bool {
        matches!(self, AccountRole::SuperAdmin)
    }

    /// Returns true if the role can enroll and configure storage host nodes.
    pub fn can_enroll_storage_node(&self) -> bool {
        matches!(self, AccountRole::SuperAdmin | AccountRole::HostAdmin)
    }

    /// Returns true if the role can approve new device pairing requests.
    pub fn can_approve_devices(&self) -> bool {
        matches!(
            self,
            AccountRole::SuperAdmin | AccountRole::HostAdmin | AccountRole::StandardUser
        )
    }

    /// Returns true if this role is at least as privileged as `other`.
    pub fn allows(&self, other: AccountRole) -> bool {
        *self >= other
    }
}

impl std::fmt::Display for AccountRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AccountRole::SuperAdmin => write!(f, "super_admin"),
            AccountRole::HostAdmin => write!(f, "host_admin"),
            AccountRole::StandardUser => write!(f, "standard_user"),
            AccountRole::GuestUser => write!(f, "guest_user"),
        }
    }
}

/// Status of an account in the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    /// Account is fully active and can authenticate.
    #[default]
    Active,
    /// Account is suspended; all sessions and authentication attempts are blocked.
    Suspended,
}

impl AccountStatus {
    /// Returns true if the account is active.
    pub fn is_active(&self) -> bool {
        matches!(self, AccountStatus::Active)
    }
}

/// Authenticated Account entity representing a login principal (`FR-IAM-001`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Unique account identifier (UUID v4 or BLAKE3-derived ID).
    pub id: String,
    /// Unique human-readable username.
    pub username: String,
    /// Argon2id password hash (`FR-IAM-003`).
    pub password_hash: String,
    /// Assigned global RBAC role (`FR-IAM-008`).
    pub role: AccountRole,
    /// Current account lifecycle status.
    pub status: AccountStatus,
    /// Optional Argon2id hash of the RFC 6238 TOTP MFA secret (`FR-IAM-004`).
    pub totp_secret_hash: Option<String>,
    /// Whether MFA is actively enforced for this account.
    pub mfa_enabled: bool,
    /// Unix timestamp (seconds) when the account was created.
    pub created_at: u64,
    /// Unix timestamp (seconds) when the account was last updated.
    pub updated_at: u64,
}

impl Account {
    /// Creates a new active account with the given credentials and role.
    pub fn new(
        id: impl Into<String>,
        username: impl Into<String>,
        password_hash: impl Into<String>,
        role: AccountRole,
        created_at: u64,
    ) -> Self {
        Self {
            id: id.into(),
            username: username.into(),
            password_hash: password_hash.into(),
            role,
            status: AccountStatus::Active,
            totp_secret_hash: None,
            mfa_enabled: false,
            created_at,
            updated_at: created_at,
        }
    }

    /// Returns a public view of the account excluding sensitive credential hashes.
    pub fn to_public_view(&self) -> AccountPublicView {
        AccountPublicView {
            id: self.id.clone(),
            username: self.username.clone(),
            role: self.role,
            status: self.status,
            mfa_enabled: self.mfa_enabled,
            created_at: self.created_at,
        }
    }
}

/// Sanitized, non-sensitive account representation safe for client responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountPublicView {
    /// Account unique ID.
    pub id: String,
    /// Account username.
    pub username: String,
    /// Assigned RBAC role.
    pub role: AccountRole,
    /// Account status.
    pub status: AccountStatus,
    /// Whether MFA is enabled.
    pub mfa_enabled: bool,
    /// Timestamp created.
    pub created_at: u64,
}

/// Household viewer profile under an account (`FR-IAM-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// Unique profile ID.
    pub id: String,
    /// Parent account ID owning this profile.
    pub account_id: String,
    /// Profile display name (e.g. "Alex", "Kids Room").
    pub name: String,
    /// Optional avatar URI or identifier.
    pub avatar: Option<String>,
    /// Optional Argon2id hash of a 4-8 digit lock PIN (`FR-IAM-002`).
    pub pin_hash: Option<String>,
    /// Whether this is a restricted kids profile.
    pub is_kids: bool,
    /// Optional content rating ceiling (e.g., "PG-13", "TV-14").
    pub content_rating_ceiling: Option<String>,
    /// Unix timestamp (seconds) when the profile was created.
    pub created_at: u64,
}

impl Profile {
    /// Creates a new profile without a PIN.
    pub fn new(
        id: impl Into<String>,
        account_id: impl Into<String>,
        name: impl Into<String>,
        is_kids: bool,
        created_at: u64,
    ) -> Self {
        Self {
            id: id.into(),
            account_id: account_id.into(),
            name: name.into(),
            avatar: None,
            pin_hash: None,
            is_kids,
            content_rating_ceiling: if is_kids {
                Some("PG".to_string())
            } else {
                None
            },
            created_at,
        }
    }

    /// Returns true if this profile is protected by a PIN.
    pub fn has_pin(&self) -> bool {
        self.pin_hash.is_some()
    }

    /// Returns a public view of the profile excluding the PIN hash.
    pub fn to_public_view(&self) -> ProfilePublicView {
        ProfilePublicView {
            id: self.id.clone(),
            account_id: self.account_id.clone(),
            name: self.name.clone(),
            avatar: self.avatar.clone(),
            has_pin: self.has_pin(),
            is_kids: self.is_kids,
            content_rating_ceiling: self.content_rating_ceiling.clone(),
            created_at: self.created_at,
        }
    }
}

/// Sanitized profile view safe for client responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilePublicView {
    /// Profile ID.
    pub id: String,
    /// Account ID.
    pub account_id: String,
    /// Display name.
    pub name: String,
    /// Avatar URL.
    pub avatar: Option<String>,
    /// Whether PIN protection is enabled.
    pub has_pin: bool,
    /// Whether this is a kids profile.
    pub is_kids: bool,
    /// Content rating ceiling.
    pub content_rating_ceiling: Option<String>,
    /// Timestamp created.
    pub created_at: u64,
}
