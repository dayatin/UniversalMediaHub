//! WebAssembly sandboxed runtime embedding backed by Wasmtime.

use tracing::{error, info, warn};
use wasmtime::{
    Caller, Config, Engine, Instance, Linker, Module, OptLevel, ResourceLimiter, Store,
};

use crate::abi::{HostContext, PluginHttpRequest, PluginHttpResponse};
use crate::capability::CapabilitySet;
use crate::config::SandboxConfig;
use crate::error::{PluginError, PluginResult};
use crate::manifest::PluginManifest;

/// Host data associated with a running WebAssembly plugin instance.
pub struct PluginStoreData {
    /// Plugin manifest metadata.
    pub manifest: PluginManifest,
    /// Active capabilities assigned to this instance.
    pub capabilities: CapabilitySet,
    /// Sandboxed scratch and file context.
    pub host_context: HostContext,
    /// Maximum linear memory ceiling in bytes.
    pub max_memory_bytes: usize,
    /// Log messages emitted by the plugin.
    pub emitted_logs: Vec<(u32, String)>,
    /// History of outbound HTTP requests submitted by the plugin.
    pub dispatched_http_requests: Vec<PluginHttpRequest>,
}

impl ResourceLimiter for PluginStoreData {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> std::result::Result<bool, wasmtime::Error> {
        if desired > self.max_memory_bytes {
            warn!(
                plugin = %self.manifest.id,
                desired_bytes = desired,
                max_bytes = self.max_memory_bytes,
                "WebAssembly linear memory growth denied: exceeded hard ceiling"
            );
            return Ok(false);
        }
        Ok(true)
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> std::result::Result<bool, wasmtime::Error> {
        Ok(desired <= 10_000)
    }
}

/// The core sandboxed WebAssembly execution engine.
#[derive(Clone)]
pub struct WasmRuntimeEngine {
    engine: Engine,
    config: SandboxConfig,
}

impl WasmRuntimeEngine {
    /// Creates a new sandboxed runtime engine with the provided configuration.
    ///
    /// # Errors
    /// Returns `PluginError::Internal` if Wasmtime configuration fails.
    pub fn new(config: SandboxConfig) -> PluginResult<Self> {
        let mut wasm_config = Config::new();
        wasm_config.consume_fuel(true);
        wasm_config.cranelift_opt_level(OptLevel::Speed);
        wasm_config.epoch_interruption(false);

        let engine = Engine::new(&wasm_config).map_err(|e| {
            PluginError::Internal(format!("Failed to initialize Wasmtime engine: {e}"))
        })?;

        Ok(Self { engine, config })
    }

    /// Accessor for current sandbox configuration.
    #[must_use]
    pub fn config(&self) -> &SandboxConfig {
        &self.config
    }

    /// Accessor for underlying Wasmtime engine.
    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Compiles and validates WebAssembly module bytecode.
    ///
    /// # Errors
    /// Returns `PluginError::Trap` or `PluginError::ManifestError` if compilation fails.
    pub fn compile_module(&self, wasm_bytes: &[u8]) -> PluginResult<Module> {
        Module::from_binary(&self.engine, wasm_bytes)
            .map_err(|e| PluginError::Trap(format!("WebAssembly module compilation failed: {e}")))
    }

    /// Instantiates a compiled module with host ABI imports and capability constraints.
    ///
    /// # Errors
    /// Returns `PluginError::SecurityViolation` or `PluginError::Trap` if linking fails.
    pub fn instantiate_plugin(
        &self,
        module: &Module,
        manifest: PluginManifest,
    ) -> PluginResult<(Store<PluginStoreData>, Instance)> {
        manifest.validate()?;
        let capabilities = manifest.capability_set()?;

        let store_data = PluginStoreData {
            manifest: manifest.clone(),
            capabilities,
            host_context: HostContext::new(self.config.max_scratch_bytes),
            max_memory_bytes: self.config.max_linear_memory_bytes,
            emitted_logs: Vec::new(),
            dispatched_http_requests: Vec::new(),
        };

        let mut store = Store::new(&self.engine, store_data);
        store.set_fuel(self.config.fuel_limit).map_err(|e| {
            PluginError::Internal(format!("Failed to set initial execution fuel: {e}"))
        })?;
        store.limiter(|data| data);

        let mut linker = Linker::new(&self.engine);
        Self::register_host_abi(&mut linker)?;

        let instance = linker.instantiate(&mut store, module).map_err(|e| {
            PluginError::Trap(format!("Failed to instantiate WebAssembly plugin: {e}"))
        })?;

        Ok((store, instance))
    }

    /// Registers the sandboxed host ABI imports with the linker.
    fn register_host_abi(linker: &mut Linker<PluginStoreData>) -> PluginResult<()> {
        // host_log: (level: i32, ptr: i32, len: i32) -> ()
        linker
            .func_wrap(
                "umh_host",
                "host_log",
                |mut caller: Caller<'_, PluginStoreData>, level: i32, ptr: i32, len: i32| {
                    if let Some(msg) = read_memory_string(&mut caller, ptr as usize, len as usize) {
                        let level_u32 = level.max(0) as u32;
                        match level_u32 {
                            1 => {
                                error!(plugin = %caller.data().manifest.id, "[WASM ERROR] {}", msg)
                            }
                            2 => warn!(plugin = %caller.data().manifest.id, "[WASM WARN] {}", msg),
                            _ => info!(plugin = %caller.data().manifest.id, "[WASM INFO] {}", msg),
                        }
                        caller.data_mut().emitted_logs.push((level_u32, msg));
                    }
                },
            )
            .map_err(|e| PluginError::Internal(format!("Linker error: {e}")))?;

        // host_scratch_get: (key_ptr: i32, key_len: i32, out_ptr: i32, max_len: i32) -> i32
        linker
            .func_wrap(
                "umh_host",
                "host_scratch_get",
                |mut caller: Caller<'_, PluginStoreData>,
                 key_ptr: i32,
                 key_len: i32,
                 out_ptr: i32,
                 max_len: i32|
                 -> i32 {
                    if !caller.data().capabilities.can_access_scratch() {
                        return -1; // Permission denied
                    }
                    let key =
                        match read_memory_string(&mut caller, key_ptr as usize, key_len as usize) {
                            Some(k) => k,
                            None => return -2, // Invalid memory
                        };

                    let val = match caller.data().host_context.get_scratch(&key) {
                        Some(v) => v.to_vec(),
                        None => return 0, // Not found
                    };

                    if val.len() > max_len as usize {
                        return -3; // Buffer too small
                    }

                    if write_memory_bytes(&mut caller, out_ptr as usize, &val).is_err() {
                        return -2;
                    }

                    val.len() as i32
                },
            )
            .map_err(|e| PluginError::Internal(format!("Linker error: {e}")))?;

        // host_scratch_set: (key_ptr: i32, key_len: i32, val_ptr: i32, val_len: i32) -> i32
        linker
            .func_wrap(
                "umh_host",
                "host_scratch_set",
                |mut caller: Caller<'_, PluginStoreData>,
                 key_ptr: i32,
                 key_len: i32,
                 val_ptr: i32,
                 val_len: i32|
                 -> i32 {
                    if !caller.data().capabilities.can_access_scratch() {
                        return -1; // Permission denied
                    }
                    let key =
                        match read_memory_string(&mut caller, key_ptr as usize, key_len as usize) {
                            Some(k) => k,
                            None => return -2,
                        };
                    let val =
                        match read_memory_bytes(&mut caller, val_ptr as usize, val_len as usize) {
                            Some(v) => v,
                            None => return -2,
                        };

                    match caller.data_mut().host_context.set_scratch(key, val) {
                        Ok(()) => 0,
                        Err(_) => -4, // Resource exceeded
                    }
                },
            )
            .map_err(|e| PluginError::Internal(format!("Linker error: {e}")))?;

        // host_http_fetch: (req_ptr: i32, req_len: i32, out_ptr: i32, max_len: i32) -> i32
        linker
            .func_wrap(
                "umh_host",
                "host_http_fetch",
                |mut caller: Caller<'_, PluginStoreData>,
                 req_ptr: i32,
                 req_len: i32,
                 out_ptr: i32,
                 max_len: i32|
                 -> i32 {
                    let req_bytes =
                        match read_memory_bytes(&mut caller, req_ptr as usize, req_len as usize) {
                            Some(b) => b,
                            None => return -2,
                        };

                    let req: PluginHttpRequest = match serde_json::from_slice(&req_bytes) {
                        Ok(r) => r,
                        Err(_) => return -5, // Invalid JSON request
                    };

                    // Enforce domain capability check
                    if !caller.data().capabilities.is_domain_allowed(&req.url) {
                        warn!(
                            plugin = %caller.data().manifest.id,
                            url = %req.url,
                            "Blocked unauthorized outbound HTTP fetch from plugin"
                        );
                        return -403; // Forbidden
                    }

                    caller.data_mut().dispatched_http_requests.push(req.clone());

                    // Simulated / mock response structure returned to plugin
                    let mock_resp = PluginHttpResponse {
                        status: 200,
                        headers: std::collections::HashMap::new(),
                        body: b"{\"status\":\"ok\"}".to_vec(),
                    };

                    let resp_json = match serde_json::to_vec(&mock_resp) {
                        Ok(j) => j,
                        Err(_) => return -6,
                    };

                    if resp_json.len() > max_len as usize {
                        return -3; // Buffer too small
                    }

                    if write_memory_bytes(&mut caller, out_ptr as usize, &resp_json).is_err() {
                        return -2;
                    }

                    resp_json.len() as i32
                },
            )
            .map_err(|e| PluginError::Internal(format!("Linker error: {e}")))?;

        Ok(())
    }
}

/// Helper function to read a UTF-8 string from instance linear memory.
fn read_memory_string<T>(caller: &mut Caller<'_, T>, ptr: usize, len: usize) -> Option<String> {
    let bytes = read_memory_bytes(caller, ptr, len)?;
    String::from_utf8(bytes).ok()
}

/// Helper function to read raw bytes from instance linear memory.
fn read_memory_bytes<T>(caller: &mut Caller<'_, T>, ptr: usize, len: usize) -> Option<Vec<u8>> {
    let memory = caller.get_export("memory")?.into_memory()?;
    let data = memory.data(caller);
    if ptr + len > data.len() {
        return None;
    }
    Some(data[ptr..ptr + len].to_vec())
}

/// Helper function to write raw bytes into instance linear memory.
fn write_memory_bytes<T>(
    caller: &mut Caller<'_, T>,
    ptr: usize,
    bytes: &[u8],
) -> Result<(), PluginError> {
    let memory = caller
        .get_export("memory")
        .and_then(wasmtime::Extern::into_memory)
        .ok_or_else(|| PluginError::Trap("Wasm instance memory export missing".to_string()))?;

    let data = memory.data_mut(caller);
    if ptr + bytes.len() > data.len() {
        return Err(PluginError::Trap(
            "Out of bounds write to Wasm linear memory".to_string(),
        ));
    }
    data[ptr..ptr + bytes.len()].copy_from_slice(bytes);
    Ok(())
}
