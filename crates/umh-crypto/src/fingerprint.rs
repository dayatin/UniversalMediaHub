//! Device identification and visual cryptographic fingerprinting.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-IAM-005`, `NFR-SEC-002`).

#![forbid(unsafe_code)]

use subtle::ConstantTimeEq;

/// Prefix assigned to all visual device fingerprints.
pub const VISUAL_FINGERPRINT_PREFIX: &str = "UMH-DEV-";

/// Computes the canonical 64-character lowercase hex DeviceId from a 32-byte public key.
#[must_use]
pub fn compute_device_id(public_key_bytes: &[u8; 32]) -> String {
    crate::hash::hash_hex(public_key_bytes)
}

/// Computes the human-verifiable visual fingerprint for an enrolled or pairing device.
///
/// Output format: `UMH-DEV-XXXX-XXXX-XXXX` (12 hex characters derived from the first 6 bytes
/// of the BLAKE3 digest of the public key, partitioned into three 4-character chunks).
#[must_use]
pub fn compute_visual_fingerprint(public_key_bytes: &[u8; 32]) -> String {
    let digest = crate::hash::hash(public_key_bytes);
    let hex_digest = hex::encode_upper(&digest[0..6]); // 12 uppercase hex characters

    format!(
        "{}{}-{}-{}",
        VISUAL_FINGERPRINT_PREFIX,
        &hex_digest[0..4],
        &hex_digest[4..8],
        &hex_digest[8..12]
    )
}

/// Verifies whether a given visual fingerprint matches a device's public key in constant time.
#[must_use]
pub fn verify_visual_fingerprint(public_key_bytes: &[u8; 32], fingerprint_to_verify: &str) -> bool {
    let expected = compute_visual_fingerprint(public_key_bytes);
    if expected.len() != fingerprint_to_verify.len() {
        return false;
    }
    expected
        .as_bytes()
        .ct_eq(fingerprint_to_verify.as_bytes())
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_id_computation() {
        let pk = [0x55u8; 32];
        let id = compute_device_id(&pk);
        assert_eq!(id.len(), 64);
        assert_eq!(id, crate::hash::hash_hex(&pk));
    }

    #[test]
    fn test_visual_fingerprint_format_and_verification() {
        let pk = [0x77u8; 32];
        let fp = compute_visual_fingerprint(&pk);

        assert!(fp.starts_with(VISUAL_FINGERPRINT_PREFIX));
        assert_eq!(fp.len(), 22); // "UMH-DEV-" (8) + 4 + 1 + 4 + 1 + 4 = 22

        // Verify structure: UMH-DEV-XXXX-XXXX-XXXX
        let parts: Vec<&str> = fp.split('-').collect();
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[0], "UMH");
        assert_eq!(parts[1], "DEV");
        assert_eq!(parts[2].len(), 4);
        assert_eq!(parts[3].len(), 4);
        assert_eq!(parts[4].len(), 4);

        // Constant time verification passes on exact match
        assert!(verify_visual_fingerprint(&pk, &fp));

        // Rejects modified fingerprint
        let corrupt_fp = format!("{}AAAA-BBBB-CCCC", VISUAL_FINGERPRINT_PREFIX);
        assert!(!verify_visual_fingerprint(&pk, &corrupt_fp));

        // Rejects different key
        let other_pk = [0x88u8; 32];
        assert!(!verify_visual_fingerprint(&other_pk, &fp));
    }
}
