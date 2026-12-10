//! Identity errors for Universal Media Hub (`FR-IAM-001`..`004`, `NFR-SEC-001`..`003`).

use thiserror::Error;

/// Errors arising in identity, authentication, credential hashing, and session management.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum IdentityError {
    /// Provided credentials (username or password) were invalid.
    #[error("Invalid credentials")]
    InvalidCredentials,

    /// Account is suspended.
    #[error("Account is suspended")]
    AccountSuspended,

    /// Account does not exist.
    #[error("Account not found: {0}")]
    AccountNotFound(String),

    /// Profile does not exist under the account.
    #[error("Profile not found: {0}")]
    ProfileNotFound(String),

    /// The profile PIN was incorrect.
    #[error("Invalid profile PIN")]
    InvalidPin,

    /// Profile PIN must be 4 to 8 digits.
    #[error("PIN must be 4 to 8 digits")]
    InvalidPinFormat,

    /// The supplied access token is invalid, corrupted, or has an invalid signature.
    #[error("Invalid token: {0}")]
    InvalidToken(String),

    /// The supplied access token has expired.
    #[error("Token expired")]
    TokenExpired,

    /// The token or session has been revoked.
    #[error("Token or session has been revoked")]
    TokenRevoked,

    /// The refresh token was invalid or expired.
    #[error("Invalid refresh token")]
    InvalidRefreshToken,

    /// A refresh token was reused, indicating potential token theft.
    #[error("Refresh token reuse detected; session terminated")]
    RefreshTokenReused,

    /// Device ID does not match the token's bound device.
    #[error("Device binding mismatch")]
    DeviceMismatch,

    /// The system has already completed the first-run bootstrap setup.
    #[error("Initial setup bootstrap has already been completed")]
    BootstrapAlreadyCompleted,

    /// The provided bootstrap setup token is invalid.
    #[error("Invalid bootstrap setup token")]
    InvalidBootstrapToken,

    /// Bootstrap setup must be performed from localhost or authorized channel.
    #[error("Bootstrap setup rejected: not from localhost")]
    BootstrapNotLocalhost,

    /// The proposed password does not satisfy minimum complexity.
    #[error("Password does not meet complexity requirements: {0}")]
    PasswordTooWeak(String),

    /// An error occurred during Argon2 password hashing or verification.
    #[error("Password hashing failure: {0}")]
    Argon2Error(String),

    /// Cryptographic signing or verification error.
    #[error("Cryptographic operation failed: {0}")]
    CryptoError(String),

    /// User is not authenticated.
    #[error("Authentication required")]
    Unauthorized,

    /// User lacks the necessary role or permissions.
    #[error("Forbidden: insufficient permissions")]
    Forbidden,

    /// Cannot demote, suspend, or delete the last active SuperAdmin account.
    #[error("Cannot suspend, demote, or delete the last active SuperAdmin account")]
    CannotModifyLastSuperAdmin,
}
