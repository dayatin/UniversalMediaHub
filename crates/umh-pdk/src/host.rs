//! Host ABI function imports and safe bindings for WebAssembly plugins.

use crate::types::{LogLevel, PluginHttpRequest, PluginHttpResponse};

#[cfg(target_arch = "wasm32")]
mod ffi {
    #[link(wasm_import_module = "umh_host")]
    extern "C" {
        pub fn host_log(level: i32, msg_ptr: i32, msg_len: i32);
        pub fn host_scratch_get(key_ptr: i32, key_len: i32, out_ptr: i32, max_len: i32) -> i32;
        pub fn host_scratch_set(key_ptr: i32, key_len: i32, val_ptr: i32, val_len: i32) -> i32;
        pub fn host_http_fetch(req_ptr: i32, req_len: i32, out_ptr: i32, max_len: i32) -> i32;
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub mod mock {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        static MOCK_SCRATCH: RefCell<HashMap<String, Vec<u8>>> = RefCell::new(HashMap::new());
        static MOCK_LOGS: RefCell<Vec<(LogLevel, String)>> = const { RefCell::new(Vec::new()) };
    }

    pub fn log(level: LogLevel, message: &str) {
        MOCK_LOGS.with(|l| l.borrow_mut().push((level, message.to_string())));
    }

    pub fn scratch_get(key: &str) -> Option<Vec<u8>> {
        MOCK_SCRATCH.with(|s| s.borrow().get(key).cloned())
    }

    pub fn scratch_set(key: &str, value: &[u8]) -> Result<(), String> {
        MOCK_SCRATCH.with(|s| {
            s.borrow_mut().insert(key.to_string(), value.to_vec());
            Ok(())
        })
    }

    pub fn http_fetch(_request: &PluginHttpRequest) -> Result<PluginHttpResponse, String> {
        Ok(PluginHttpResponse {
            status: 200,
            headers: HashMap::new(),
            body: b"{\"status\":\"ok\"}".to_vec(),
        })
    }
}

/// Logs a message to the host with the specified severity.
pub fn log(level: LogLevel, message: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        let bytes = message.as_bytes();
        unsafe {
            ffi::host_log(
                level as i32,
                bytes.as_ptr() as usize as i32,
                bytes.len() as i32,
            );
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        mock::log(level, message);
    }
}

/// Logs an informational message.
pub fn log_info(message: &str) {
    log(LogLevel::Info, message);
}

/// Logs a warning message.
pub fn log_warn(message: &str) {
    log(LogLevel::Warn, message);
}

/// Logs an error message.
pub fn log_error(message: &str) {
    log(LogLevel::Error, message);
}

/// Retrieves a value from the plugin's private scratch storage.
pub fn scratch_get(key: &str) -> Option<Vec<u8>> {
    #[cfg(target_arch = "wasm32")]
    {
        let mut buffer = vec![0u8; 65536]; // 64 KiB scratch query buffer
        let key_bytes = key.as_bytes();
        let res = unsafe {
            ffi::host_scratch_get(
                key_bytes.as_ptr() as usize as i32,
                key_bytes.len() as i32,
                buffer.as_mut_ptr() as usize as i32,
                buffer.len() as i32,
            )
        };
        if res > 0 {
            buffer.truncate(res as usize);
            Some(buffer)
        } else {
            None
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        mock::scratch_get(key)
    }
}

/// Persists a key-value pair into the plugin's private scratch storage.
pub fn scratch_set(key: &str, value: &[u8]) -> Result<(), String> {
    #[cfg(target_arch = "wasm32")]
    {
        let key_bytes = key.as_bytes();
        let res = unsafe {
            ffi::host_scratch_set(
                key_bytes.as_ptr() as usize as i32,
                key_bytes.len() as i32,
                value.as_ptr() as usize as i32,
                value.len() as i32,
            )
        };
        if res == 0 {
            Ok(())
        } else {
            Err(format!("host_scratch_set returned error code {res}"))
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        mock::scratch_set(key, value)
    }
}

/// Dispatches an outbound sandboxed HTTP request via the host.
pub fn http_fetch(request: &PluginHttpRequest) -> Result<PluginHttpResponse, String> {
    #[cfg(target_arch = "wasm32")]
    {
        let req_bytes = serde_json::to_vec(request).map_err(|e| e.to_string())?;
        let mut buffer = vec![0u8; 1_048_576]; // 1 MiB response buffer
        let res = unsafe {
            ffi::host_http_fetch(
                req_bytes.as_ptr() as usize as i32,
                req_bytes.len() as i32,
                buffer.as_mut_ptr() as usize as i32,
                buffer.len() as i32,
            )
        };

        if res < 0 {
            return Err(format!("host_http_fetch failed with code {res}"));
        }

        buffer.truncate(res as usize);
        serde_json::from_slice(&buffer).map_err(|e| format!("Failed to parse HTTP response: {e}"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        mock::http_fetch(request)
    }
}
