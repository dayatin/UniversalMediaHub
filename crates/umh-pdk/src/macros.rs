//! Export macros for registering UMH plugin entrypoints.

/// Exports a struct implementing `MetadataScraperPlugin` as the Wasm plugin entrypoint.
#[macro_export]
macro_rules! export_metadata_scraper {
    ($plugin_ty:ident) => {
        #[no_mangle]
        pub extern "C" fn umh_plugin_invoke(in_ptr: i32, in_len: i32) -> i32 {
            if in_ptr < 0 || in_len < 0 {
                return -1;
            }

            let slice = unsafe { std::slice::from_raw_parts(in_ptr as *const u8, in_len as usize) };

            let req: $crate::ScrapeRequest = match serde_json::from_slice(slice) {
                Ok(r) => r,
                Err(e) => {
                    $crate::host::log_error(&format!("Failed to parse ScrapeRequest: {e}"));
                    return -2;
                }
            };

            let mut plugin = <$plugin_ty as Default>::default();
            match $crate::traits::MetadataScraperPlugin::scrape(&mut plugin, req) {
                Ok(metadata) => {
                    let out_bytes = match serde_json::to_vec(&metadata) {
                        Ok(b) => b,
                        Err(e) => {
                            $crate::host::log_error(&format!(
                                "Failed to serialize ScrapedMetadata: {e}"
                            ));
                            return -3;
                        }
                    };

                    let out_ptr = (in_ptr + in_len + 64) as *mut u8;
                    unsafe {
                        std::ptr::copy_nonoverlapping(out_bytes.as_ptr(), out_ptr, out_bytes.len());
                    }

                    out_bytes.len() as i32
                }
                Err(err_msg) => {
                    $crate::host::log_error(&format!("Plugin scraping failed: {err_msg}"));
                    -4
                }
            }
        }
    };
}

/// Exports a struct implementing `NotificationSinkPlugin` as the Wasm plugin entrypoint.
#[macro_export]
macro_rules! export_notification_sink {
    ($plugin_ty:ident) => {
        #[no_mangle]
        pub extern "C" fn umh_plugin_invoke(in_ptr: i32, in_len: i32) -> i32 {
            if in_ptr < 0 || in_len < 0 {
                return -1;
            }

            let slice = unsafe { std::slice::from_raw_parts(in_ptr as *const u8, in_len as usize) };

            let event: $crate::NotificationEvent = match serde_json::from_slice(slice) {
                Ok(e) => e,
                Err(err) => {
                    $crate::host::log_error(&format!("Failed to parse NotificationEvent: {err}"));
                    return -2;
                }
            };

            let mut plugin = <$plugin_ty as Default>::default();
            match $crate::traits::NotificationSinkPlugin::handle_notification(&mut plugin, event) {
                Ok(()) => 0,
                Err(err_msg) => {
                    $crate::host::log_error(&format!("Notification sink failed: {err_msg}"));
                    -4
                }
            }
        }
    };
}
