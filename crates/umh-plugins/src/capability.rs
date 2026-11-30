//! Capability-based security model and permission verification for UMH plugins.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::error::{PluginError, PluginResult};

/// Individual capability permission grant for a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", content = "target")]
pub enum Capability {
    /// Permission to read normalized media metadata (title, year, genres, plot, cast).
    #[serde(rename = "media:read_metadata")]
    MediaReadMetadata,

    /// Permission to read and write private isolated scratch key-value store.
    #[serde(rename = "storage:scratch_read_write")]
    StorageScratchReadWrite,

    /// Permission to dispatch user/system notifications.
    #[serde(rename = "notification:dispatch")]
    NotificationDispatch,

    /// Permission to make outbound HTTP requests to an approved domain pattern.
    #[serde(rename = "network:outbound")]
    NetworkOutbound(String),

    /// Permission to read a specific Storage Root by ID in read-only mode.
    #[serde(rename = "storage:read_only")]
    StorageReadOnly(String),
}

/// A validated collection of capabilities assigned to a plugin.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitySet {
    capabilities: HashSet<Capability>,
}

impl CapabilitySet {
    /// Creates an empty, deny-all capability set.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            capabilities: HashSet::new(),
        }
    }

    /// Creates a capability set from an iterable of capabilities after validating security invariants.
    ///
    /// # Errors
    /// Returns `PluginError::SecurityViolation` if forbidden capabilities are detected.
    pub fn try_from_iter<I: IntoIterator<Item = Capability>>(iter: I) -> PluginResult<Self> {
        let mut set = HashSet::new();
        for cap in iter {
            Self::validate_capability(&cap)?;
            set.insert(cap);
        }
        Ok(Self { capabilities: set })
    }

    /// Validates an individual capability against forbidden scopes and wildcards.
    fn validate_capability(cap: &Capability) -> PluginResult<()> {
        match cap {
            Capability::NetworkOutbound(domain) => {
                let trimmed = domain.trim();
                if trimmed.is_empty() {
                    return Err(PluginError::SecurityViolation(
                        "Outbound network capability domain cannot be empty".to_string(),
                    ));
                }
                if trimmed == "*"
                    || trimmed == "*.*"
                    || trimmed == "http://*"
                    || trimmed == "https://*"
                {
                    return Err(PluginError::SecurityViolation(
                        "Wildcard outbound network access is forbidden. Specific domain must be declared."
                            .to_string(),
                    ));
                }
                // Disallow localhost / private subnet bypass
                let lower = trimmed.to_lowercase();
                if lower == "localhost"
                    || lower == "127.0.0.1"
                    || lower == "::1"
                    || lower.starts_with("192.168.")
                    || lower.starts_with("10.")
                {
                    return Err(PluginError::SecurityViolation(format!(
                        "Outbound access to private/loopback network address '{trimmed}' is strictly forbidden"
                    )));
                }
            }
            Capability::StorageReadOnly(root_id) => {
                if root_id.trim().is_empty() {
                    return Err(PluginError::SecurityViolation(
                        "Storage root ID cannot be empty".to_string(),
                    ));
                }
                if root_id.contains("..") || root_id.contains('/') || root_id.contains('\\') {
                    return Err(PluginError::SecurityViolation(
                        "Storage root ID contains illegal path traversal characters".to_string(),
                    ));
                }
            }
            Capability::MediaReadMetadata
            | Capability::StorageScratchReadWrite
            | Capability::NotificationDispatch => {}
        }
        Ok(())
    }

    /// Grants a capability to the set, validating security constraints.
    pub fn grant(&mut self, cap: Capability) -> PluginResult<()> {
        Self::validate_capability(&cap)?;
        self.capabilities.insert(cap);
        Ok(())
    }

    /// Returns whether the plugin has permission to read media metadata.
    #[must_use]
    pub fn can_read_media_metadata(&self) -> bool {
        self.capabilities.contains(&Capability::MediaReadMetadata)
    }

    /// Returns whether the plugin has permission to use scratch storage.
    #[must_use]
    pub fn can_access_scratch(&self) -> bool {
        self.capabilities
            .contains(&Capability::StorageScratchReadWrite)
    }

    /// Returns whether the plugin has permission to dispatch notifications.
    #[must_use]
    pub fn can_dispatch_notifications(&self) -> bool {
        self.capabilities
            .contains(&Capability::NotificationDispatch)
    }

    /// Verifies if an outbound network request to a target host is permitted.
    #[must_use]
    pub fn is_domain_allowed(&self, target_domain: &str) -> bool {
        let target_clean = target_domain
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap_or("")
            .split(':')
            .next()
            .unwrap_or("")
            .to_lowercase();

        for cap in &self.capabilities {
            if let Capability::NetworkOutbound(allowed) = cap {
                let allowed_lower = allowed.to_lowercase();
                if allowed_lower.starts_with("*.") {
                    let suffix = &allowed_lower[1..]; // e.g. ".discord.com"
                    if target_clean.ends_with(suffix) && target_clean.len() > suffix.len() {
                        return true;
                    }
                } else if allowed_lower == target_clean {
                    return true;
                }
            }
        }
        false
    }

    /// Checks if access to a specific storage root ID is permitted.
    #[must_use]
    pub fn is_storage_root_allowed(&self, root_id: &str) -> bool {
        for cap in &self.capabilities {
            if let Capability::StorageReadOnly(allowed) = cap {
                if allowed == root_id {
                    return true;
                }
            }
        }
        false
    }

    /// Returns a slice/iterator of all granted capabilities.
    pub fn iter(&self) -> impl Iterator<Item = &Capability> {
        self.capabilities.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_capability_set() {
        let set = CapabilitySet::empty();
        assert!(!set.can_read_media_metadata());
        assert!(!set.can_access_scratch());
        assert!(!set.can_dispatch_notifications());
        assert!(!set.is_domain_allowed("google.com"));
        assert!(!set.is_storage_root_allowed("root_1"));
        assert_eq!(set.iter().count(), 0);
    }

    #[test]
    fn test_storage_root_path_traversal_denied() {
        let cap = Capability::StorageReadOnly("../traversal".to_string());
        assert!(CapabilitySet::try_from_iter(vec![cap]).is_err());
    }
}
