//! Thread-safe dynamic plugin lifecycle manager.

use std::collections::HashMap;
use std::sync::RwLock;
use tracing::{error, info, warn};
use wasmtime::{AsContextMut, Module};

use crate::abi::{NotificationEvent, ScrapeRequest, ScrapedMetadata};
use crate::config::SandboxConfig;
use crate::error::{PluginError, PluginResult};
use crate::manifest::PluginManifest;
use crate::runtime::WasmRuntimeEngine;
use crate::supervisor::PluginSupervisor;
use crate::PluginStatus;

/// Metadata snapshot describing a loaded plugin.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PluginInfo {
    /// Reverse-DNS plugin ID.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Version string.
    pub version: String,
    /// Plugin category.
    pub plugin_type: crate::manifest::PluginType,
    /// Current lifecycle status.
    pub status: PluginStatus,
    /// Granted capabilities.
    pub capabilities: Vec<crate::capability::Capability>,
    /// Lifetime total traps.
    pub total_traps: u64,
    /// Lifetime total successes.
    pub total_successes: u64,
}

/// In-memory representation of a compiled and loaded plugin.
struct LoadedPlugin {
    manifest: PluginManifest,
    #[allow(dead_code)]
    wasm_bytes: Vec<u8>,
    module: Module,
}

/// The centralized plugin manager coordinating runtime instances, manifests, and supervisor health.
pub struct PluginManager {
    engine: WasmRuntimeEngine,
    supervisor: RwLock<PluginSupervisor>,
    plugins: RwLock<HashMap<String, LoadedPlugin>>,
}

impl PluginManager {
    /// Creates a new plugin manager with default sandbox configuration.
    ///
    /// # Errors
    /// Returns `PluginError::Internal` if Wasmtime initialization fails.
    pub fn new() -> PluginResult<Self> {
        Self::with_config(SandboxConfig::default())
    }

    /// Creates a new plugin manager with custom sandbox configuration.
    ///
    /// # Errors
    /// Returns `PluginError::Internal` if Wasmtime initialization fails.
    pub fn with_config(config: SandboxConfig) -> PluginResult<Self> {
        let engine = WasmRuntimeEngine::new(config)?;
        Ok(Self {
            engine,
            supervisor: RwLock::new(PluginSupervisor::new()),
            plugins: RwLock::new(HashMap::new()),
        })
    }

    /// Loads, validates, and compiles a WebAssembly plugin.
    ///
    /// # Errors
    /// Returns `PluginError` on validation, signature mismatch, or compilation failure.
    pub fn load_plugin(&self, manifest: PluginManifest, wasm_bytes: Vec<u8>) -> PluginResult<()> {
        manifest.validate()?;
        manifest.verify_wasm_integrity(&wasm_bytes)?;

        let module = self.engine.compile_module(&wasm_bytes)?;
        let plugin_id = manifest.id.clone();

        {
            let mut sup = self
                .supervisor
                .write()
                .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
            sup.register(&plugin_id, PluginStatus::Active);
        }

        {
            let mut loaded = self
                .plugins
                .write()
                .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
            loaded.insert(
                plugin_id.clone(),
                LoadedPlugin {
                    manifest,
                    wasm_bytes,
                    module,
                },
            );
        }

        info!(plugin = %plugin_id, "Plugin successfully validated, compiled, and registered");
        Ok(())
    }

    /// Enables an installed plugin.
    ///
    /// # Errors
    /// Returns `PluginError::PluginNotFound` if plugin does not exist.
    pub fn enable_plugin(&self, plugin_id: &str) -> PluginResult<()> {
        let mut sup = self
            .supervisor
            .write()
            .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
        sup.set_status(plugin_id, PluginStatus::Active)
    }

    /// Disables an installed plugin.
    ///
    /// # Errors
    /// Returns `PluginError::PluginNotFound` if plugin does not exist.
    pub fn disable_plugin(&self, plugin_id: &str) -> PluginResult<()> {
        let mut sup = self
            .supervisor
            .write()
            .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
        sup.set_status(plugin_id, PluginStatus::Disabled)
    }

    /// Administratively unquarantines a plugin.
    ///
    /// # Errors
    /// Returns `PluginError::PluginQuarantined` if cooldown period has not elapsed and force is false.
    pub fn unquarantine_plugin(&self, plugin_id: &str, force: bool) -> PluginResult<()> {
        let mut sup = self
            .supervisor
            .write()
            .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
        sup.unquarantine(
            plugin_id,
            self.engine.config().quarantine_cooldown_secs,
            force,
        )
    }

    /// Unloads and unregisters a plugin.
    ///
    /// # Errors
    /// Returns `PluginError::PluginNotFound` if the plugin was not loaded.
    pub fn unload_plugin(&self, plugin_id: &str) -> PluginResult<()> {
        {
            let mut loaded = self
                .plugins
                .write()
                .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
            loaded
                .remove(plugin_id)
                .ok_or_else(|| PluginError::PluginNotFound(plugin_id.to_string()))?;
        }
        {
            let mut sup = self
                .supervisor
                .write()
                .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
            sup.unregister(plugin_id);
        }
        info!(plugin = %plugin_id, "Plugin successfully unloaded");
        Ok(())
    }

    /// Retrieves current lifecycle status of a plugin.
    ///
    /// # Errors
    /// Returns `PluginError::PluginNotFound` if plugin does not exist.
    pub fn get_status(&self, plugin_id: &str) -> PluginResult<PluginStatus> {
        let sup = self
            .supervisor
            .read()
            .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
        sup.get_health(plugin_id)
            .map(|h| h.status)
            .ok_or_else(|| PluginError::PluginNotFound(plugin_id.to_string()))
    }

    /// Lists summary information for all registered plugins.
    #[must_use]
    pub fn list_plugins(&self) -> Vec<PluginInfo> {
        let loaded = match self.plugins.read() {
            Ok(l) => l,
            Err(_) => return Vec::new(),
        };
        let sup = match self.supervisor.read() {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };

        let mut list = Vec::new();
        for (id, plugin) in loaded.iter() {
            let health = sup.get_health(id);
            list.push(PluginInfo {
                id: id.clone(),
                name: plugin.manifest.name.clone(),
                version: plugin.manifest.version.clone(),
                plugin_type: plugin.manifest.plugin_type,
                status: health.map_or(PluginStatus::Disabled, |h| h.status),
                capabilities: plugin.manifest.capabilities.clone(),
                total_traps: health.map_or(0, |h| h.total_traps),
                total_successes: health.map_or(0, |h| h.total_successes),
            });
        }
        list
    }

    /// Low-level execution invoking an exported symbol inside a sandboxed Wasm instance.
    ///
    /// # Errors
    /// Returns `PluginError` on trap, fuel exhaustion, memory fault, or serialization error.
    pub fn invoke_raw(&self, plugin_id: &str, input_payload: &[u8]) -> PluginResult<Vec<u8>> {
        // Step 1: Supervisor callable check
        {
            let sup = self
                .supervisor
                .read()
                .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
            sup.check_callable(plugin_id)?;
        }

        // Step 2: Retrieve module and manifest
        let (module, manifest) = {
            let loaded = self
                .plugins
                .read()
                .map_err(|e| PluginError::Internal(format!("Lock poison: {e}")))?;
            let p = loaded
                .get(plugin_id)
                .ok_or_else(|| PluginError::PluginNotFound(plugin_id.to_string()))?;
            (p.module.clone(), p.manifest.clone())
        };

        // Step 3: Instantiate sandbox instance
        let (mut store, instance) = self.engine.instantiate_plugin(&module, manifest.clone())?;

        // Step 4: Locate exported entrypoint
        let entrypoint_func = instance
            .get_typed_func::<(i32, i32), i32>(&mut store, &manifest.entrypoint)
            .map_err(|e| {
                PluginError::Trap(format!(
                    "Missing exported function '{}': {e}",
                    manifest.entrypoint
                ))
            })?;

        // Step 5: Write input payload into Wasm linear memory
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| PluginError::Trap("Wasm linear memory export not found".to_string()))?;

        let input_ptr = 1024usize; // Standard scratch offset
        let input_len = input_payload.len();
        let mem_data = memory.data_mut(&mut store);
        if input_ptr + input_len > mem_data.len() {
            return Err(PluginError::ResourceExceeded(
                "Input payload exceeds available initial linear memory".to_string(),
            ));
        }
        mem_data[input_ptr..input_ptr + input_len].copy_from_slice(input_payload);

        // Step 6: Invoke with fuel metering and trap containment
        let call_res = entrypoint_func.call(&mut store, (input_ptr as i32, input_len as i32));

        match call_res {
            Ok(ret_code) => {
                if ret_code < 0 {
                    let err_msg =
                        format!("Plugin entrypoint returned negative error code: {ret_code}");
                    warn!(plugin = %plugin_id, code = ret_code, "Plugin execution returned error code");
                    self.record_supervisor_trap(plugin_id, &err_msg);
                    return Err(PluginError::Trap(err_msg));
                }

                // Parse output length and buffer
                let out_ptr = input_ptr + input_len + 64;
                let out_len = ret_code as usize;
                let mem_slice = memory.data(&store);
                if out_ptr + out_len > mem_slice.len() {
                    let err_msg =
                        "Plugin returned output pointer outside linear memory".to_string();
                    self.record_supervisor_trap(plugin_id, &err_msg);
                    return Err(PluginError::Trap(err_msg));
                }

                let output_bytes = mem_slice[out_ptr..out_ptr + out_len].to_vec();

                // Record success with supervisor
                if let Ok(mut sup) = self.supervisor.write() {
                    sup.record_success(plugin_id);
                }

                Ok(output_bytes)
            }
            Err(trap_err) => {
                let is_fuel = trap_err.to_string().contains("fuel")
                    || store.as_context_mut().get_fuel().unwrap_or(1) == 0;
                let err_detail = if is_fuel {
                    "Instruction fuel exhausted (CPU budget ceiling exceeded)".to_string()
                } else {
                    format!("WebAssembly execution trap: {trap_err}")
                };

                error!(plugin = %plugin_id, error = %err_detail, "Sandboxed execution trapped");
                self.record_supervisor_trap(plugin_id, &err_detail);

                if is_fuel {
                    Err(PluginError::ResourceExceeded(err_detail))
                } else {
                    Err(PluginError::Trap(err_detail))
                }
            }
        }
    }

    /// Invokes a metadata scraper plugin with typed parameters.
    ///
    /// # Errors
    /// Returns `PluginError` on trap, capability violation, or decoding failure.
    pub fn scrape_metadata(
        &self,
        plugin_id: &str,
        request: &ScrapeRequest,
    ) -> PluginResult<ScrapedMetadata> {
        let input_bytes = serde_json::to_vec(request)
            .map_err(|e| PluginError::Serialization(format!("ScrapeRequest serialization: {e}")))?;

        let output_bytes = self.invoke_raw(plugin_id, &input_bytes)?;

        serde_json::from_slice::<ScrapedMetadata>(&output_bytes).map_err(|e| {
            PluginError::Serialization(format!("ScrapedMetadata deserialization failed: {e}"))
        })
    }

    /// Dispatches an event to a notification sink plugin.
    ///
    /// # Errors
    /// Returns `PluginError` on trap or notification failure.
    pub fn dispatch_notification(
        &self,
        plugin_id: &str,
        event: &NotificationEvent,
    ) -> PluginResult<()> {
        let input_bytes = serde_json::to_vec(event).map_err(|e| {
            PluginError::Serialization(format!("NotificationEvent serialization: {e}"))
        })?;

        let _ = self.invoke_raw(plugin_id, &input_bytes)?;
        Ok(())
    }

    fn record_supervisor_trap(&self, plugin_id: &str, reason: &str) {
        if let Ok(mut sup) = self.supervisor.write() {
            sup.record_trap(
                plugin_id,
                reason,
                self.engine.config().max_consecutive_traps,
            );
        }
    }
}
