//! Memory-hard password and PIN hashing using Argon2id (`FR-IAM-003`, `NFR-SEC-002`).

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};

use crate::error::IdentityError;

/// Production Argon2id parameters per `FR-IAM-003`:
/// - Memory: 19,456 KiB (~19 MB)
/// - Iterations: 2
/// - Parallelism: 1
/// - Output length: 32 bytes (256-bit tag)
pub const DEFAULT_M_COST: u32 = 19456;
/// Default iterations (time cost) for Argon2id.
pub const DEFAULT_T_COST: u32 = 2;
/// Default lanes (parallelism) for Argon2id.
pub const DEFAULT_P_COST: u32 = 1;
/// Minimum allowed password length.
pub const MIN_PASSWORD_LEN: usize = 8;
/// Maximum allowed password length (prevent DoS via massive inputs).
pub const MAX_PASSWORD_LEN: usize = 256;

/// Configuration for Argon2id credential hashing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordHasherConfig {
    /// Memory cost in KiB.
    pub m_cost: u32,
    /// Time cost (iterations).
    pub t_cost: u32,
    /// Parallelism (lanes).
    pub p_cost: u32,
}

impl Default for PasswordHasherConfig {
    fn default() -> Self {
        Self {
            m_cost: DEFAULT_M_COST,
            t_cost: DEFAULT_T_COST,
            p_cost: DEFAULT_P_COST,
        }
    }
}

impl PasswordHasherConfig {
    /// Fast configuration for unit tests to avoid slowing down CI test runs.
    pub fn fast_test() -> Self {
        Self {
            m_cost: 1024,
            t_cost: 1,
            p_cost: 1,
        }
    }

    /// Build an `Argon2` instance with this configuration.
    fn to_argon2(self) -> Result<Argon2<'static>, IdentityError> {
        let params = Params::new(self.m_cost, self.t_cost, self.p_cost, Some(32))
            .map_err(|e| IdentityError::Argon2Error(e.to_string()))?;
        Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
    }
}

/// Hashes a password using standard production Argon2id parameters (`FR-IAM-003`).
pub fn hash_password(password: &str) -> Result<String, IdentityError> {
    hash_password_with_config(password, &PasswordHasherConfig::default())
}

/// Hashes a password using the specified configuration (e.g. `fast_test` during tests).
pub fn hash_password_with_config(
    password: &str,
    config: &PasswordHasherConfig,
) -> Result<String, IdentityError> {
    validate_password_strength(password)?;

    let salt = SaltString::generate(&mut OsRng);
    let argon2 = config.to_argon2()?;
    let password_hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| IdentityError::Argon2Error(e.to_string()))?
        .to_string();

    Ok(password_hash)
}

/// Verifies a password against an Argon2id PHC-formatted hash string in constant time.
pub fn verify_password(password: &str, password_hash: &str) -> Result<bool, IdentityError> {
    let parsed_hash =
        PasswordHash::new(password_hash).map_err(|e| IdentityError::Argon2Error(e.to_string()))?;

    // Argon2::default().verify_password uses constant-time string comparison internally.
    let argon2 = Argon2::default();
    match argon2.verify_password(password.as_bytes(), &parsed_hash) {
        Ok(()) => Ok(true),
        Err(argon2::password_hash::Error::Password) => Ok(false),
        Err(e) => Err(IdentityError::Argon2Error(e.to_string())),
    }
}

/// Validates that a proposed password meets length and safety requirements.
pub fn validate_password_strength(password: &str) -> Result<(), IdentityError> {
    if password.len() < MIN_PASSWORD_LEN {
        return Err(IdentityError::PasswordTooWeak(format!(
            "Password must be at least {MIN_PASSWORD_LEN} characters"
        )));
    }
    if password.len() > MAX_PASSWORD_LEN {
        return Err(IdentityError::PasswordTooWeak(format!(
            "Password cannot exceed {MAX_PASSWORD_LEN} characters"
        )));
    }
    if password.trim().is_empty() {
        return Err(IdentityError::PasswordTooWeak(
            "Password cannot consist entirely of whitespace".to_string(),
        ));
    }
    Ok(())
}

/// Hashes a profile PIN (4 to 8 digits) using Argon2id (`FR-IAM-002`).
pub fn hash_pin(pin: &str) -> Result<String, IdentityError> {
    hash_pin_with_config(pin, &PasswordHasherConfig::default())
}

/// Hashes a profile PIN using the specified configuration.
pub fn hash_pin_with_config(
    pin: &str,
    config: &PasswordHasherConfig,
) -> Result<String, IdentityError> {
    validate_pin(pin)?;
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = config.to_argon2()?;
    let pin_hash = argon2
        .hash_password(pin.as_bytes(), &salt)
        .map_err(|e| IdentityError::Argon2Error(e.to_string()))?
        .to_string();

    Ok(pin_hash)
}

/// Verifies a profile PIN against an Argon2id hash.
pub fn verify_pin(pin: &str, pin_hash: &str) -> Result<bool, IdentityError> {
    validate_pin(pin)?;
    verify_password(pin, pin_hash)
}

/// Validates that a PIN consists of 4 to 8 ASCII digits.
pub fn validate_pin(pin: &str) -> Result<(), IdentityError> {
    if pin.len() < 4 || pin.len() > 8 || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err(IdentityError::InvalidPinFormat);
    }
    Ok(())
}
