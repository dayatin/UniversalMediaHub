//! `umh-host`: Primary Hub and Storage Host Node daemon service for Universal Media Hub (`FR-HOST-001`, `FR-HOST-002`, `FR-HOST-003`).

#![forbid(unsafe_code)]

use std::env;
use std::path::Path;
use std::process;
use tracing::{error, info, warn};
use umh_api::{default_shutdown_signal, ApiServer, ApiServerConfig, AppState, NodeRole};
use umh_core::logging::{init_tracing, LoggingConfig};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_storage::db::SqliteDb;

/// Parsed CLI configuration options.
#[derive(Debug)]
struct CliOptions {
    bind_addr: String,
    node_role: NodeRole,
}

impl CliOptions {
    fn parse() -> Self {
        let args: Vec<String> = env::args().collect();
        let mut bind_addr = env::var("UMH_BIND_ADDR")
            .or_else(|_| env::var("BIND_ADDR"))
            .or_else(|_| env::var("UMH_HTTP_PORT").map(|p| format!("0.0.0.0:{p}")))
            .unwrap_or_else(|_| "127.0.0.1:8080".to_string());

        let mut node_role = env::var("UMH_ROLE")
            .ok()
            .and_then(|r| match r.to_lowercase().as_str() {
                "storagenode" | "storage" | "node" => Some(NodeRole::StorageNode),
                "hybrid" => Some(NodeRole::Hybrid),
                "primaryhub" | "primary" | "hub" => Some(NodeRole::PrimaryHub),
                _ => None,
            })
            .unwrap_or(NodeRole::PrimaryHub);

        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "-h" | "--help" => {
                    println!(
                        "Universal Media Hub (UMH) Host Daemon v{}",
                        env!("CARGO_PKG_VERSION")
                    );
                    println!();
                    println!("USAGE:");
                    println!("    umh-host [OPTIONS]");
                    println!();
                    println!("OPTIONS:");
                    println!("    -b, --bind <ADDR>       Bind address and port (default: 127.0.0.1:8080)");
                    println!("    -p, --port <PORT>       Port shortcut for 127.0.0.1:<PORT>");
                    println!("    -r, --role <ROLE>       Operating role: PrimaryHub, StorageNode, Hybrid");
                    println!("    -h, --help              Print help information");
                    process::exit(0);
                }
                "-b" | "--bind" if i + 1 < args.len() => {
                    bind_addr = args[i + 1].clone();
                    i += 1;
                }
                "-p" | "--port" if i + 1 < args.len() => {
                    let port = &args[i + 1];
                    bind_addr = format!("127.0.0.1:{port}");
                    i += 1;
                }
                "-r" | "--role" if i + 1 < args.len() => {
                    node_role = match args[i + 1].to_lowercase().as_str() {
                        "storagenode" | "storage" | "node" => NodeRole::StorageNode,
                        "hybrid" => NodeRole::Hybrid,
                        _ => NodeRole::PrimaryHub,
                    };
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }

        Self {
            bind_addr,
            node_role,
        }
    }
}

#[tokio::main]
async fn main() {
    // 1. Initialize structured logging & tracing
    let _ = init_tracing(&LoggingConfig::default());

    let cli = CliOptions::parse();

    info!(
        "Universal Media Hub (UMH) Host Daemon v{} initializing...",
        env!("CARGO_PKG_VERSION")
    );
    info!("Target OS: {} ({})", env::consts::OS, env::consts::ARCH);
    info!("Operating Node Role: {}", cli.node_role.as_str());

    // 2. Load or initialize persistent 32-byte host identity master seed
    let data_host_dir = Path::new("data/host");
    let _ = std::fs::create_dir_all(data_host_dir);
    let seed_path = data_host_dir.join("identity.seed");
    let master_seed: [u8; 32] = match std::fs::read(&seed_path) {
        Ok(bytes) if bytes.len() == 32 => {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&bytes);
            arr
        }
        _ => {
            let ephemeral = DeviceIdentityKeypair::generate();
            let (signing_raw, _) = ephemeral.export_private_keys();
            let generated = *signing_raw;
            if let Err(e) = std::fs::write(&seed_path, generated) {
                warn!(
                    "Could not persist host identity seed to {}: {e}",
                    seed_path.display()
                );
            } else {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(
                        &seed_path,
                        std::fs::Permissions::from_mode(0o600),
                    );
                }
            }
            generated
        }
    };

    let keypair = DeviceIdentityKeypair::from_seed(&master_seed);
    let session_signing_key =
        umh_crypto::hash::derive_key("umh:session:hmac-blake3-signing-key", &master_seed);
    info!("Device Fingerprint: {}", keypair.visual_fingerprint());

    // 3. Configure API server & remote CORS origins
    let mut config = ApiServerConfig {
        bind_addr: cli.bind_addr.clone(),
        node_role: cli.node_role,
        ..Default::default()
    };
    if let Ok(extra_origins) = env::var("UMH_CORS_ORIGINS") {
        for origin in extra_origins
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !config.cors_allowed_origins.iter().any(|o| o == origin) {
                config.cors_allowed_origins.push(origin.to_string());
            }
        }
    }

    // 4. Initialize SQLite dual-pool database & restore enrolled storage roots
    let db_path = data_host_dir.join("umh.db");
    let db = match SqliteDb::open_and_migrate(&db_path).await {
        Ok(db) => {
            info!(
                "SQLite persistence database connected at {}",
                db_path.display()
            );
            Some(db)
        }
        Err(e) => {
            warn!(
                "Failed to open SQLite database at {} ({e}); running in-memory",
                db_path.display()
            );
            None
        }
    };

    let state = AppState::new(config, keypair, db).with_session_signing_key(session_signing_key);
    let hw_caps = state.probe_hardware_acceleration(Path::new("ffmpeg")).await;
    info!(
        preferred_engine = hw_caps.preferred.as_str(),
        h264_encoder = hw_caps.preferred.h264_encoder(),
        has_gpu_acceleration = hw_caps.has_gpu_acceleration,
        max_concurrent_transcodes = hw_caps.max_concurrency,
        "Hardware video acceleration capabilities configured"
    );
    if let Err(e) = state
        .storage_manager
        .load_persisted_roots(&state.device_id())
        .await
    {
        warn!("Failed to restore persisted storage roots: {e}");
    }

    // Spawn background startup + periodic incremental auto-rescan loop across enrolled roots
    let rescan_interval_secs: u64 = env::var("UMH_AUTO_RESCAN_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(300);
    if rescan_interval_secs > 0 {
        let scan_state = state.clone();
        tokio::spawn(async move {
            loop {
                if !scan_state.storage_manager.list_roots().is_empty() {
                    let _ = umh_api::routes::media::run_media_scan(&scan_state, None, false).await;
                }
                tokio::time::sleep(std::time::Duration::from_secs(rescan_interval_secs)).await;
            }
        });
    }

    // Write setup bootstrap token for first-run zero-cloud administration (FR-IAM-001)
    if let Some(token) = state.bootstrap_manager.get_token() {
        let _ = std::fs::create_dir_all("data");
        let _ = std::fs::write("data/setup_token.txt", &token);
        info!("============================================================");
        info!(" First-Run Setup Bootstrap Token: {}", token);
        info!(" Written to: data/setup_token.txt");
        info!("============================================================");
    }

    let server = ApiServer::new(state);

    info!("Starting UMH API Server on {}", cli.bind_addr);

    // 4. Launch server with OS signal listener (Ctrl+C / SIGTERM)
    if let Err(e) = server.run_with_shutdown(default_shutdown_signal()).await {
        error!("Fatal server runtime failure: {e}");
        process::exit(1);
    }

    info!("Universal Media Hub Host Service shutdown complete.");
}
