//! `umh-identity`: Accounts, user profiles, credential hashing, session tokens, and bootstrap setup.
//!
//! Provides zero-cloud identity management adhering to `FR-IAM-001` through `FR-IAM-005`
//! and nonfunctional security requirements `NFR-SEC-001` through `NFR-SEC-003`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod account;
pub mod agent;
pub mod bootstrap;
pub mod device;
pub mod error;
pub mod manager;
pub mod password;
pub mod session;

// Re-exports of key types
pub use account::{
    Account, AccountPublicView, AccountRole, AccountStatus, Profile, ProfilePublicView,
};
pub use agent::{
    derive_agent_session_key_from_dh, generate_agent_pair_code, normalize_agent_pair_code,
    session_key_fingerprint, AgentEnrollmentCoordinator, AgentEnrollmentReceipt,
    AgentEnrollmentRecord, AgentEnrollmentRequest, AgentPairingTicket, AgentTransportMode,
    AgentWatchedRootSummary, AGENT_PAIRING_CODE_TTL_SECS, MAX_AGENT_AUTH_SKEW_SECS,
};
pub use bootstrap::{BootstrapManager, BootstrapState};
pub use device::{EnrolledDevice, EnrolledDeviceManager};
pub use error::IdentityError;
pub use manager::AccountManager;
pub use password::{
    hash_password, hash_pin, validate_password_strength, validate_pin, verify_password, verify_pin,
    PasswordHasherConfig,
};
pub use session::{
    PersistedSessionSnapshot, SessionClaims, SessionInfo, SessionTokenManager, TokenPair,
    DEFAULT_ACCESS_TOKEN_TTL_SECS, DEFAULT_REFRESH_TOKEN_TTL_SECS,
};
