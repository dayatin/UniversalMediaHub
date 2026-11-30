//! `umh-host`: Primary Hub and Storage Host Node daemon service for Universal Media Hub (`FR-HOST-001`, `FR-HOST-002`, `FR-HOST-003`).

#![forbid(unsafe_code)]

use std::env;
use std::process;
use tracing::{error, info};
use umh_api::{default_shutdown_signal, ApiServer, ApiServerConfig, AppState, NodeRole};
use umh_core::logging::{init_tracing, LoggingConfig};
use umh_crypto::identity::DeviceIdentityKeypair;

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

    // 2. Initialize device identity keypair
    let keypair = DeviceIdentityKeypair::generate();
    info!("Device Fingerprint: {}", keypair.visual_fingerprint());

    // 3. Configure API server
    let config = ApiServerConfig {
        bind_addr: cli.bind_addr.clone(),
        node_role: cli.node_role,
        ..Default::default()
    };

    let state = AppState::new(config, keypair, None);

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
