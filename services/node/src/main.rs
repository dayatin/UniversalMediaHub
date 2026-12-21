//! `umh-node`: Standalone Universal Device Node daemon binary (`FR-MESH-001`, `FR-MESH-002`).

#![forbid(unsafe_code)]

use std::env;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process;
use std::time::Duration;
use tracing::{error, info};
use umh_api::default_shutdown_signal;
use umh_core::logging::{init_tracing, LoggingConfig};
use umh_node::{NodeConfig, NodeIdentityStore, NodeRootSpec, UniversalNodeRuntime};
use umh_storage::StorageAccessMode;

struct NodeCli {
    config: NodeConfig,
    healthcheck: bool,
    print_identity: bool,
}

fn parse_cli() -> NodeCli {
    let args: Vec<String> = env::args().collect();
    let mut cfg = NodeConfig {
        data_dir: env::var("UMH_NODE_DATA_DIR")
            .map_or_else(|_| PathBuf::from("./umh-node-data"), PathBuf::from),
        bind_addr: env::var("UMH_NODE_BIND_ADDR")
            .or_else(|_| env::var("UMH_BIND_ADDR"))
            .unwrap_or_else(|_| "127.0.0.1:8090".to_string()),
        node_name: env::var("UMH_NODE_NAME").unwrap_or_else(|_| "UMH Device Node".to_string()),
        initial_roots: Vec::new(),
        removable_poll_secs: env::var("UMH_NODE_POLL_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(15),
        optional_hub_url: env::var("UMH_HUB_URL")
            .ok()
            .filter(|s| !s.trim().is_empty()),
    };
    let mut healthcheck = false;
    let mut print_identity = false;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--data-dir" if i + 1 < args.len() => {
                i += 1;
                cfg.data_dir = PathBuf::from(&args[i]);
            }
            "--bind" if i + 1 < args.len() => {
                i += 1;
                cfg.bind_addr.clone_from(&args[i]);
            }
            "--name" if i + 1 < args.len() => {
                i += 1;
                cfg.node_name.clone_from(&args[i]);
            }
            "--root" if i + 1 < args.len() => {
                i += 1;
                let p = PathBuf::from(&args[i]);
                let label = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Local Root")
                    .to_string();
                cfg.initial_roots.push(NodeRootSpec {
                    name: label,
                    path: p,
                    access_mode: StorageAccessMode::ReadWrite,
                    storage_class: None,
                    quota_bytes: None,
                    versioning_enabled: false,
                });
            }
            "--poll-secs" if i + 1 < args.len() => {
                i += 1;
                if let Ok(secs) = args[i].parse::<u64>() {
                    cfg.removable_poll_secs = secs;
                }
            }
            "--hub-url" if i + 1 < args.len() => {
                i += 1;
                cfg.optional_hub_url = Some(args[i].clone());
            }
            "--healthcheck" => healthcheck = true,
            "--print-identity" => print_identity = true,
            _ => {}
        }
        i += 1;
    }

    NodeCli {
        config: cfg,
        healthcheck,
        print_identity,
    }
}

fn run_healthcheck(bind_addr: &str) -> bool {
    let target = if let Some(port) = bind_addr.strip_prefix("0.0.0.0:") {
        format!("127.0.0.1:{port}")
    } else if let Some(port) = bind_addr.strip_prefix("[::]:") {
        format!("127.0.0.1:{port}")
    } else {
        bind_addr.to_string()
    };

    let Ok(addr) = target.parse::<SocketAddr>() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_secs(3)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let req =
        format!("GET /health/readiness HTTP/1.1\r\nHost: {target}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }

    let mut buf = [0u8; 512];
    match stream.read(&mut buf) {
        Ok(n) if n > 0 => {
            let head = String::from_utf8_lossy(&buf[..n]);
            head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
        }
        _ => false,
    }
}

#[tokio::main]
async fn main() {
    let cli = parse_cli();

    if cli.healthcheck {
        process::exit(i32::from(!run_healthcheck(&cli.config.bind_addr)));
    }

    if cli.print_identity {
        match NodeIdentityStore::load_or_create(&cli.config.identity_path()) {
            Ok(kp) => {
                println!("{}", kp.device_id());
                process::exit(0);
            }
            Err(err) => {
                eprintln!("Failed loading node identity: {err}");
                process::exit(1);
            }
        }
    }

    let _ = init_tracing(&LoggingConfig::default());

    let runtime = match UniversalNodeRuntime::boot(cli.config).await {
        Ok(rt) => rt,
        Err(err) => {
            error!(error = %err, "Failed booting umh-node runtime");
            process::exit(1);
        }
    };

    let snap = runtime.health_snapshot();
    info!(
        device_id = %snap.device_id,
        bind_addr = %runtime.config().bind_addr,
        standalone = snap.standalone_mode,
        active_roots = snap.active_roots,
        "Starting umh-node HTTP/WebSocket API listener"
    );

    if let Err(err) = runtime.serve(default_shutdown_signal()).await {
        error!(error = %err, "umh-node terminated with error");
        process::exit(1);
    }
}
