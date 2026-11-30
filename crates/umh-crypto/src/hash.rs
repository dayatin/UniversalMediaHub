//! BLAKE3 cryptographic hashing, keyed hashing, and key derivation primitives.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`NFR-SEC-002`, `FR-FIL-004`).

#![forbid(unsafe_code)]

/// Computes the 256-bit BLAKE3 hash of an arbitrary byte slice.
#[must_use]
pub fn hash(data: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(data);
    *hasher.finalize().as_bytes()
}

/// Computes the lowercase hexadecimal representation of a 256-bit BLAKE3 hash.
#[must_use]
pub fn hash_hex(data: &[u8]) -> String {
    let digest = hash(data);
    hex::encode(digest)
}

/// Computes a keyed BLAKE3 MAC using a 256-bit secret key.
#[must_use]
pub fn keyed_hash(key: &[u8; 32], data: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_keyed(key);
    hasher.update(data);
    *hasher.finalize().as_bytes()
}

/// Derives a 256-bit subkey from key material in a specified domain separation context.
///
/// In accordance with the BLAKE3 specification, the context string should be a
/// globally unique identifier, e.g. `"universalmediahub 2026-11-29 device-pairing"`.
#[must_use]
pub fn derive_key(context: &str, key_material: &[u8]) -> [u8; 32] {
    blake3::derive_key(context, key_material)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blake3_hashing_consistency() {
        let input = b"Universal Media Hub zero-cloud self-hosted media platform";
        let h1 = hash(input);
        let h2 = hash(input);
        assert_eq!(h1, h2);
        assert_ne!(h1, [0u8; 32]);

        let hex_val = hash_hex(input);
        assert_eq!(hex_val.len(), 64);
        assert_eq!(hex_val, hex::encode(h1));
    }

    #[test]
    fn test_keyed_hashing_authenticity() {
        let key1 = [0x42u8; 32];
        let key2 = [0x99u8; 32];
        let data = b"Signed message content";

        let mac1 = keyed_hash(&key1, data);
        let mac2 = keyed_hash(&key2, data);

        assert_ne!(mac1, mac2);
        assert_eq!(mac1, keyed_hash(&key1, data));
    }

    #[test]
    fn test_key_derivation_domain_separation() {
        let ikm = b"Initial Keying Material 2026";
        let subkey_a = derive_key("umh:auth:session", ikm);
        let subkey_b = derive_key("umh:storage:encryption", ikm);

        assert_ne!(subkey_a, subkey_b);
        assert_eq!(subkey_a, derive_key("umh:auth:session", ikm));
    }
}
