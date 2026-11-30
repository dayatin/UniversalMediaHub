//! Fault containment, panic isolation, and trap quarantine supervisor.

use std::collections::HashMap;
use std::time::{Duration, Instant};
use tracing::{error, info, warn};

use crate::error::{PluginError, PluginResult};
use crate::PluginStatus;

/// Health and reliability metrics for an individual plugin.
#[derive(Debug, Clone)]
pub struct PluginHealthRecord {
    /// Unique plugin identifier.
    pub plugin_id: String,
    /// Current lifecycle status.
    pub status: PluginStatus,
    /// Number of consecutive execution traps.
    pub consecutive_traps: u32,
    /// Lifetime total number of traps encountered.
    pub total_traps: u64,
    /// Lifetime total number of successful invocations.
    pub total_successes: u64,
    /// Timestamp of the most recent trap.
    pub last_trap_time: Option<Instant>,
    /// Timestamp when the plugin entered quarantine.
    pub quarantine_time: Option<Instant>,
    /// Reason explaining why the plugin was quarantined.
    pub quarantine_reason: Option<String>,
}

impl PluginHealthRecord {
    /// Creates a new default active health record for a registered plugin.
    #[must_use]
    pub fn new(plugin_id: String, initial_status: PluginStatus) -> Self {
        Self {
            plugin_id,
            status: initial_status,
            consecutive_traps: 0,
            total_traps: 0,
            total_successes: 0,
            last_trap_time: None,
            quarantine_time: None,
            quarantine_reason: None,
        }
    }
}

/// The plugin supervisor governs fault isolation, trap thresholds, and quarantine transitions.
#[derive(Debug, Default)]
pub struct PluginSupervisor {
    records: HashMap<String, PluginHealthRecord>,
}

impl PluginSupervisor {
    /// Creates a new supervisor instance.
    #[must_use]
    pub fn new() -> Self {
        Self {
            records: HashMap::new(),
        }
    }

    /// Registers a plugin with its initial lifecycle status.
    pub fn register(&mut self, plugin_id: &str, initial_status: PluginStatus) {
        self.records.insert(
            plugin_id.to_string(),
            PluginHealthRecord::new(plugin_id.to_string(), initial_status),
        );
    }

    /// Verifies if a plugin is currently callable.
    ///
    /// # Errors
    /// Returns `PluginError::PluginQuarantined` or `PluginError::PluginDisabled`.
    pub fn check_callable(&self, plugin_id: &str) -> PluginResult<()> {
        let record = self
            .records
            .get(plugin_id)
            .ok_or_else(|| PluginError::PluginNotFound(plugin_id.to_string()))?;

        match record.status {
            PluginStatus::Active => Ok(()),
            PluginStatus::Disabled => Err(PluginError::PluginDisabled(plugin_id.to_string())),
            PluginStatus::Quarantined => Err(PluginError::PluginQuarantined {
                id: plugin_id.to_string(),
                reason: record
                    .quarantine_reason
                    .clone()
                    .unwrap_or_else(|| "Excessive traps triggered quarantine".to_string()),
            }),
        }
    }

    /// Records a successful execution, resetting consecutive trap count.
    pub fn record_success(&mut self, plugin_id: &str) {
        if let Some(record) = self.records.get_mut(plugin_id) {
            record.consecutive_traps = 0;
            record.total_successes = record.total_successes.saturating_add(1);
        }
    }

    /// Records an execution trap or fatal error, evaluating quarantine thresholds.
    pub fn record_trap(
        &mut self,
        plugin_id: &str,
        trap_detail: &str,
        max_consecutive: u32,
    ) -> PluginStatus {
        let now = Instant::now();
        let record = match self.records.get_mut(plugin_id) {
            Some(r) => r,
            None => {
                let mut new_record =
                    PluginHealthRecord::new(plugin_id.to_string(), PluginStatus::Active);
                new_record.consecutive_traps = 1;
                new_record.total_traps = 1;
                new_record.last_trap_time = Some(now);
                self.records.insert(plugin_id.to_string(), new_record);
                return PluginStatus::Active;
            }
        };

        record.consecutive_traps = record.consecutive_traps.saturating_add(1);
        record.total_traps = record.total_traps.saturating_add(1);
        record.last_trap_time = Some(now);

        warn!(
            plugin = %plugin_id,
            consecutive = record.consecutive_traps,
            threshold = max_consecutive,
            detail = %trap_detail,
            "Plugin execution encountered trap"
        );

        if record.consecutive_traps >= max_consecutive {
            record.status = PluginStatus::Quarantined;
            record.quarantine_time = Some(now);
            let reason = format!(
                "Triggered {} consecutive traps (limit {}): {}",
                record.consecutive_traps, max_consecutive, trap_detail
            );
            record.quarantine_reason = Some(reason.clone());
            error!(
                plugin = %plugin_id,
                reason = %reason,
                "Plugin has been QUARANTINED by supervisor"
            );
        }

        record.status
    }

    /// Manually or administratively removes a plugin from quarantine.
    ///
    /// # Errors
    /// Returns `PluginError::PluginQuarantined` if the cooldown period has not elapsed (unless `force` is true).
    pub fn unquarantine(
        &mut self,
        plugin_id: &str,
        cooldown_secs: u64,
        force: bool,
    ) -> PluginResult<()> {
        let record = self
            .records
            .get_mut(plugin_id)
            .ok_or_else(|| PluginError::PluginNotFound(plugin_id.to_string()))?;

        if record.status != PluginStatus::Quarantined {
            return Ok(());
        }

        if !force {
            if let Some(q_time) = record.quarantine_time {
                let elapsed = q_time.elapsed();
                let cooldown = Duration::from_secs(cooldown_secs);
                if elapsed < cooldown {
                    let remaining = cooldown.saturating_sub(elapsed).as_secs();
                    return Err(PluginError::PluginQuarantined {
                        id: plugin_id.to_string(),
                        reason: format!(
                            "Quarantine cooldown active: {remaining}s remaining before unquarantine permitted"
                        ),
                    });
                }
            }
        }

        info!(plugin = %plugin_id, "Plugin successfully unquarantined and returned to Active status");
        record.status = PluginStatus::Active;
        record.consecutive_traps = 0;
        record.quarantine_reason = None;
        record.quarantine_time = None;
        Ok(())
    }

    /// Explicitly updates the lifecycle status of a plugin (e.g. enable or disable).
    pub fn set_status(&mut self, plugin_id: &str, new_status: PluginStatus) -> PluginResult<()> {
        let record = self
            .records
            .get_mut(plugin_id)
            .ok_or_else(|| PluginError::PluginNotFound(plugin_id.to_string()))?;

        record.status = new_status;
        if new_status == PluginStatus::Quarantined && record.quarantine_time.is_none() {
            record.quarantine_time = Some(Instant::now());
        }
        Ok(())
    }

    /// Retrieves health record for a specific plugin.
    #[must_use]
    pub fn get_health(&self, plugin_id: &str) -> Option<&PluginHealthRecord> {
        self.records.get(plugin_id)
    }

    /// Unregisters and purges health records for an unloaded plugin.
    pub fn unregister(&mut self, plugin_id: &str) -> Option<PluginHealthRecord> {
        self.records.remove(plugin_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supervisor_lifecycle_transitions() {
        let mut sup = PluginSupervisor::new();
        sup.register("test.plugin", PluginStatus::Disabled);

        assert!(sup.check_callable("test.plugin").is_err());
        assert!(sup.set_status("test.plugin", PluginStatus::Active).is_ok());
        assert!(sup.check_callable("test.plugin").is_ok());

        sup.record_success("test.plugin");
        let health = sup.get_health("test.plugin").unwrap();
        assert_eq!(health.total_successes, 1);
        assert_eq!(health.consecutive_traps, 0);

        assert!(sup.unregister("test.plugin").is_some());
        assert!(sup.get_health("test.plugin").is_none());
    }
}
