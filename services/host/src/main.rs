//! `umh-host`: Primary Hub and Storage Host Node daemon service for Universal Media Hub (`FR-HOST-001`, `FR-HOST-002`, `FR-HOST-003`).

#![forbid(unsafe_code)]

mod agent;

use std::env;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::process;
use std::time::Duration;
use tracing::{error, info, warn};
use umh_api::{
    default_shutdown_signal, ApiServer, ApiServerConfig, AppState, BackupScheduleConfig,
    EncryptedBackupResult, NodeRole,
};
use umh_core::logging::{init_tracing_with_otlp, LoggingConfig, OtlpConfig};
use umh_crypto::{
    identity::DeviceIdentityKeypair, BackupKdfParams, R2BackupClient, R2BackupPushReport,
};
use umh_federation::AgentWatchedRoot;
use umh_storage::db::SqliteDb;

/// Parsed CLI configuration options.
#[derive(Debug)]
struct CliOptions {
    bind_addr: String,
    node_role: NodeRole,
    agent_mode: bool,
    agent_hub_url: Option<String>,
    agent_pair_code: Option<String>,
    agent_watch_dirs: Vec<String>,
    agent_heartbeat_secs: u64,
    agent_tailscale_mtls: bool,
    node_name: Option<String>,
    advertise_url: Option<String>,
    pair_token: Option<String>,
    relay_url: Option<String>,
    relay_data_addr: Option<String>,
    healthcheck: bool,
    migrate_check: bool,
    backup_now: bool,
    backup_out: Option<String>,
    restore_file: Option<String>,
    backup_passphrase: Option<String>,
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

impl CliOptions {
    fn parse() -> Self {
        let args: Vec<String> = env::args().collect();
        let mut bind_addr = env::var("UMH_BIND_ADDR")
            .or_else(|_| env::var("BIND_ADDR"))
            .or_else(|_| env::var("UMH_HTTP_PORT").map(|p| format!("0.0.0.0:{p}")))
            .unwrap_or_else(|_| "127.0.0.1:8080".to_string());

        let raw_role_env = env::var("UMH_ROLE").ok();
        let mut agent_mode = raw_role_env.as_deref().is_some_and(|r| {
            matches!(
                r.trim().to_ascii_lowercase().as_str(),
                "storageagent" | "storage_agent" | "storage-agent" | "agent"
            )
        });
        let mut node_role = raw_role_env
            .as_deref()
            .and_then(|r| match r.trim().to_ascii_lowercase().as_str() {
                "storagenode" | "storage" | "node" | "storageagent" | "storage_agent"
                | "storage-agent" | "agent" => Some(NodeRole::StorageNode),
                "hybrid" => Some(NodeRole::Hybrid),
                "primaryhub" | "primary" | "hub" => Some(NodeRole::PrimaryHub),
                _ => None,
            })
            .unwrap_or(NodeRole::PrimaryHub);
        let mut agent_hub_url = env::var("UMH_HUB_URL")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut agent_pair_code = env::var("UMH_AGENT_PAIR_CODE")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut agent_watch_dirs: Vec<String> = env::var("UMH_AGENT_WATCH_DIRS")
            .ok()
            .map(|raw| {
                raw.split([';', ','])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let mut agent_heartbeat_secs = env::var("UMH_AGENT_HEARTBEAT_SECS")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(15)
            .max(5);
        let mut agent_tailscale_mtls = env::var("UMH_AGENT_TAILSCALE_MTLS").ok().is_some_and(|v| {
            matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes")
        });

        let mut node_name = env::var("UMH_NODE_NAME")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut advertise_url = env::var("UMH_PUBLIC_URL")
            .or_else(|_| env::var("UMH_ADVERTISE_URL"))
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut pair_token = env::var("UMH_FEDERATION_PAIR_TOKEN")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut relay_url = env::var("UMH_RELAY_URL")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut relay_data_addr = env::var("UMH_RELAY_DATA_ADDR")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut healthcheck = false;
        let mut migrate_check = false;
        let mut backup_now = false;
        let mut backup_out: Option<String> = None;
        let mut restore_file: Option<String> = None;
        let mut backup_passphrase = env::var("UMH_BACKUP_PASSPHRASE")
            .ok()
            .filter(|s| !s.trim().is_empty());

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
                    println!("    -r, --role <ROLE>       Operating role: PrimaryHub, StorageNode, StorageAgent, Hybrid");
                    println!("        --hub <URL>         Primary Hub URL for --role StorageAgent");
                    println!("        --pair-code <CODE>  XXXX-XXXX onboarding code for --role StorageAgent");
                    println!("        --watch <DIR>       Local directory watched by StorageAgent (repeatable)");
                    println!("        --heartbeat-secs N  Agent heartbeat & diff interval in seconds (default: 15)");
                    println!("        --tailscale-mtls    Prefer Tailscale mTLS identity over Noise/X25519");
                    println!("        --name <NAME>       Friendly node display name in federation cluster");
                    println!("        --endpoint <URL>    Public/LAN URL advertised for federation pairing");
                    println!("        --pair-token <TOK>  Static federation pairing secret for StorageNodes");
                    println!("        --relay <URL>       Blind relay control endpoint (e.g. umh-relay://host:9090)");
                    println!("        --healthcheck       Probe running host readiness and exit");
                    println!("        --migrate-check     Validate DB schema & create pre-upgrade snapshot");
                    println!(
                        "        --backup-now        Create verified encrypted snapshot and exit"
                    );
                    println!("        --backup-out <DIR>  Destination directory for --backup-now");
                    println!("        --restore <FILE>    Restore encrypted UMHENCB1 backup into UMH_DATA_DIR");
                    println!("        --backup-passphrase Passphrase protecting encrypted backup/restore");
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
                    match args[i + 1].trim().to_ascii_lowercase().as_str() {
                        "storageagent" | "storage_agent" | "storage-agent" | "agent" => {
                            agent_mode = true;
                            node_role = NodeRole::StorageNode;
                        }
                        "storagenode" | "storage" | "node" => {
                            agent_mode = false;
                            node_role = NodeRole::StorageNode;
                        }
                        "hybrid" => {
                            agent_mode = false;
                            node_role = NodeRole::Hybrid;
                        }
                        _ => {
                            agent_mode = false;
                            node_role = NodeRole::PrimaryHub;
                        }
                    }
                    i += 1;
                }
                "--hub" if i + 1 < args.len() => {
                    agent_hub_url = Some(args[i + 1].clone());
                    i += 1;
                }
                "--pair-code" if i + 1 < args.len() => {
                    agent_pair_code = Some(args[i + 1].clone());
                    i += 1;
                }
                "--watch" if i + 1 < args.len() => {
                    agent_watch_dirs.push(args[i + 1].clone());
                    i += 1;
                }
                "--heartbeat-secs" if i + 1 < args.len() => {
                    if let Ok(secs) = args[i + 1].trim().parse::<u64>() {
                        agent_heartbeat_secs = secs.max(5);
                    }
                    i += 1;
                }
                "--tailscale-mtls" => {
                    agent_tailscale_mtls = true;
                }
                "--name" if i + 1 < args.len() => {
                    node_name = Some(args[i + 1].clone());
                    i += 1;
                }
                "--endpoint" if i + 1 < args.len() => {
                    advertise_url = Some(args[i + 1].clone());
                    i += 1;
                }
                "--pair-token" if i + 1 < args.len() => {
                    pair_token = Some(args[i + 1].clone());
                    i += 1;
                }
                "--relay" if i + 1 < args.len() => {
                    relay_url = Some(args[i + 1].clone());
                    i += 1;
                }
                "--relay-data" if i + 1 < args.len() => {
                    relay_data_addr = Some(args[i + 1].clone());
                    i += 1;
                }
                "--healthcheck" => {
                    healthcheck = true;
                }
                "--migrate-check" => {
                    migrate_check = true;
                }
                "--backup-now" => {
                    backup_now = true;
                }
                "--backup-out" if i + 1 < args.len() => {
                    backup_out = Some(args[i + 1].clone());
                    i += 1;
                }
                "--restore" if i + 1 < args.len() => {
                    restore_file = Some(args[i + 1].clone());
                    i += 1;
                }
                "--backup-passphrase" if i + 1 < args.len() => {
                    backup_passphrase = Some(args[i + 1].clone());
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }

        Self {
            bind_addr,
            node_role,
            agent_mode,
            agent_hub_url,
            agent_pair_code,
            agent_watch_dirs,
            agent_heartbeat_secs,
            agent_tailscale_mtls,
            node_name,
            advertise_url,
            pair_token,
            relay_url,
            relay_data_addr,
            healthcheck,
            migrate_check,
            backup_now,
            backup_out,
            restore_file,
            backup_passphrase,
        }
    }
}

#[tokio::main]
async fn main() {
    let cli = CliOptions::parse();
    if cli.healthcheck {
        if run_healthcheck(&cli.bind_addr) {
            process::exit(0);
        }
        eprintln!("umh-host healthcheck failed against {}", cli.bind_addr);
        process::exit(1);
    }

    if cli.migrate_check {
        let configured_data_dir = env::var("UMH_DATA_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "data/host".to_string());
        let data_host_dir = Path::new(&configured_data_dir);
        let _ = std::fs::create_dir_all(data_host_dir);
        let db_path = data_host_dir.join("umh.db");
        match SqliteDb::open_file(&db_path).await {
            Ok(db) => {
                match umh_storage::run_preflight_checks(db.write_pool(), Some(&db_path)).await {
                    Ok(report) => {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&report).unwrap_or_default()
                        );
                        db.close().await;
                        process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("Pre-flight migration check failed: {e}");
                        db.close().await;
                        process::exit(1);
                    }
                }
            }
            Err(e) => {
                eprintln!("Failed opening DB for pre-flight check: {e}");
                process::exit(1);
            }
        }
    }

    if let Some(ref restore_path) = cli.restore_file {
        let configured_data_dir = env::var("UMH_DATA_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "data/host".to_string());
        let data_host_dir = Path::new(&configured_data_dir);
        let passphrase = cli
            .backup_passphrase
            .as_deref()
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| {
                eprintln!("--restore requires --backup-passphrase or UMH_BACKUP_PASSPHRASE");
                process::exit(1);
            });
        let bytes = std::fs::read(restore_path).unwrap_or_else(|e| {
            eprintln!("Failed reading encrypted backup {restore_path}: {e}");
            process::exit(1);
        });
        match umh_api::restore_encrypted_host_backup(&bytes, passphrase, data_host_dir).await {
            Ok(report) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_default()
                );
                process::exit(0);
            }
            Err(e) => {
                eprintln!("Encrypted backup restore failed: {e}");
                process::exit(1);
            }
        }
    }

    if cli.backup_now {
        let configured_data_dir = env::var("UMH_DATA_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "data/host".to_string());
        let data_host_dir = Path::new(&configured_data_dir);
        let passphrase = cli
            .backup_passphrase
            .as_deref()
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| {
                eprintln!("--backup-now requires --backup-passphrase or UMH_BACKUP_PASSPHRASE");
                process::exit(1);
            });
        let db_path = data_host_dir.join("umh.db");
        let db = SqliteDb::open_file(&db_path).await.unwrap_or_else(|e| {
            eprintln!("Failed opening {} for backup: {e}", db_path.display());
            process::exit(1);
        });
        let seed_bytes = std::fs::read(data_host_dir.join("identity.seed")).unwrap_or_default();
        let kp = if seed_bytes.len() == 32 {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&seed_bytes);
            DeviceIdentityKeypair::from_seed(&arr)
        } else {
            DeviceIdentityKeypair::generate()
        };
        let state =
            AppState::new(ApiServerConfig::default(), kp, Some(db)).with_data_dir(data_host_dir);
        let cfg = BackupScheduleConfig::from_env(data_host_dir);
        let out_dir = cli
            .backup_out
            .as_deref()
            .map(Path::new)
            .unwrap_or(&cfg.backup_dir);
        match run_backup_snapshot_with_r2(
            &state,
            passphrase,
            out_dir,
            cfg.retention_count,
            R2BackupClient::from_env().as_ref(),
        )
        .await
        {
            Ok((res, Some(r2_report))) => {
                let combined = serde_json::json!({
                    "local": res,
                    "r2": r2_report,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&combined).unwrap_or_default()
                );
                process::exit(0);
            }
            Ok((res, None)) => {
                println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
                process::exit(0);
            }
            Err(e) => {
                eprintln!("{e}");
                process::exit(1);
            }
        }
    }

    // 1. Initialize structured logging & optional OTLP tracing export
    let otlp_handle = init_tracing_with_otlp(&LoggingConfig::default(), OtlpConfig::from_env())
        .ok()
        .flatten();

    info!(
        "Universal Media Hub (UMH) Host Daemon v{} initializing...",
        env!("CARGO_PKG_VERSION")
    );
    info!("Target OS: {} ({})", env::consts::OS, env::consts::ARCH);
    info!("Operating Node Role: {}", cli.node_role.as_str());

    // 2. Load or initialize persistent 32-byte host identity master seed
    let configured_data_dir = env::var("UMH_DATA_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "data/host".to_string());
    let data_host_dir = Path::new(&configured_data_dir);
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

    let state = AppState::new(config, keypair, db)
        .with_data_dir(data_host_dir)
        .with_session_signing_key(session_signing_key)
        .with_local_ai_from_env();
    if let Some(handle) = otlp_handle {
        info!(
            endpoint = %handle.config.traces_url(),
            service_name = %handle.config.service_name,
            "OTLP HTTP trace exporter active"
        );
        umh_api::spawn_otlp_exporter(handle, std::sync::Arc::clone(&state.telemetry));
    }
    spawn_host_backup_scheduler(
        state.clone(),
        BackupScheduleConfig::from_env(data_host_dir),
        R2BackupClient::from_env(),
    );
    state.configure_federation(
        cli.node_name.clone(),
        cli.advertise_url.clone(),
        cli.pair_token.clone(),
    );

    if let Some(ref relay_url_val) = cli.relay_url {
        match umh_networking::relay::resolve_relay_addrs(
            relay_url_val,
            cli.relay_data_addr.as_deref(),
        )
        .await
        {
            Ok((ctrl_addr, data_addr)) => {
                let loopback_target = if cli.bind_addr.starts_with("0.0.0.0:") {
                    cli.bind_addr.replacen("0.0.0.0:", "127.0.0.1:", 1)
                } else {
                    cli.bind_addr.clone()
                };
                if let Ok(local_http_addr) = loopback_target.parse::<std::net::SocketAddr>() {
                    state.configure_relay_tunnel(
                        relay_url_val.clone(),
                        ctrl_addr.to_string(),
                        data_addr.to_string(),
                    );
                    info!(
                        relay_url = %relay_url_val,
                        control_addr = %ctrl_addr,
                        data_addr = %data_addr,
                        "Spawning automatic outbound Blind Relay E2E tunnel dialer"
                    );
                    let kp = std::sync::Arc::clone(&state.device_keypair);
                    let tel = std::sync::Arc::clone(&state.relay_telemetry);
                    tokio::spawn(async move {
                        umh_networking::relay::run_host_relay_dialer(
                            ctrl_addr,
                            data_addr,
                            local_http_addr,
                            kp,
                            tel,
                            std::future::pending::<()>(),
                        )
                        .await;
                    });
                } else {
                    warn!(bind_addr = %cli.bind_addr, "Cannot start relay dialer: invalid bind SocketAddr");
                }
            }
            Err(e) => {
                warn!(relay_url = %relay_url_val, error = %e, "Failed resolving UMH_RELAY_URL; relay tunnel disabled");
            }
        }
    }
    if let Some(ref ai_mgr) = state.ai_manager {
        info!(
            provider = ai_mgr.config().provider_type.as_str(),
            model_dir = %ai_mgr.config().model_directory.display(),
            max_memory_mb = ai_mgr.config().max_memory_mb,
            max_cpu_threads = ai_mgr.config().max_cpu_threads,
            "Privacy-first local AI enabled (zero outbound network calls)"
        );
    } else {
        info!("Local AI disabled by default (0 MB AI RAM overhead); set UMH_ENABLE_LOCAL_AI=1 to enable");
    }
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
    if let Err(e) = state.hydrate_identity_from_db().await {
        warn!("Failed to restore persisted identity state: {e}");
    }
    if let Err(e) = state.hydrate_catalog_history_and_audit_from_db().await {
        warn!("Failed to restore persisted catalog, history, favorites, and audit state: {e}");
    }
    if let Err(e) = state.hydrate_shares_from_db().await {
        warn!("Failed to restore persisted share links: {e}");
    }
    if let Err(e) = state.hydrate_federation_from_db().await {
        warn!("Failed to restore persisted federation nodes/hubs: {e}");
    }

    // Spawn periodic multi-node federation sync loop on Hub/Hybrid nodes
    let fed_sync_secs: u64 = env::var("UMH_FEDERATION_SYNC_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(30);
    if fed_sync_secs > 0 && cli.node_role != NodeRole::StorageNode {
        let fed_state = state.clone();
        tokio::spawn(async move {
            loop {
                if fed_state
                    .federated_nodes
                    .read()
                    .map(|g| !g.is_empty())
                    .unwrap_or(false)
                {
                    let _ = umh_api::routes::federation::sync_all_federated_nodes(&fed_state).await;
                }
                tokio::time::sleep(std::time::Duration::from_secs(fed_sync_secs)).await;
            }
        });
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
    let setup_token_path = if env::var_os("UMH_DATA_DIR").is_some() {
        data_host_dir.join("setup_token.txt")
    } else {
        std::path::PathBuf::from("data/setup_token.txt")
    };
    if let Some(token) = state.bootstrap_manager.get_token() {
        if let Some(parent) = setup_token_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&setup_token_path, &token);
        info!("============================================================");
        info!(" First-Run Setup Bootstrap Token: {}", token);
        info!(" Written to: {}", setup_token_path.display());
        info!("============================================================");
    } else if setup_token_path.exists() {
        let _ = std::fs::remove_file(&setup_token_path);
    }

    let ts_state = state.clone();
    tokio::spawn(async move {
        umh_api::routes::remote_access::auto_configure_tailscale_on_boot(&ts_state).await;
    });

    // Opt-in Cloudflare Discovery Worker heartbeat (zero-knowledge signed endpoints only; disabled unless UMH_DISCOVERY_WORKER_URL is set)
    if let Ok(raw_worker_url) = env::var("UMH_DISCOVERY_WORKER_URL") {
        if let Some(worker_url) = umh_networking::normalize_worker_base_url(&raw_worker_url) {
            let hub_code = env::var("UMH_DISCOVERY_CODE")
                .ok()
                .and_then(|c| umh_networking::normalize_discovery_code(&c))
                .unwrap_or_else(|| umh_networking::derive_default_hub_code(&state.device_keypair));
            let heartbeat_secs = env::var("UMH_DISCOVERY_HEARTBEAT_SECS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|&v| v >= 60)
                .unwrap_or(umh_networking::DEFAULT_DISCOVERY_HEARTBEAT_SECS);
            let disc_state = state.clone();
            info!(
                hub_code = %hub_code,
                worker_url = %worker_url,
                heartbeat_secs,
                "Enabling opt-in Cloudflare Discovery Worker heartbeat"
            );
            tokio::spawn(async move {
                // Allow initial Tailscale auto-configuration 3s to settle before first publish
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                loop {
                    let remote =
                        umh_api::routes::remote_access::collect_remote_access_status(&disc_state)
                            .await;
                    let canonical = (!remote.canonical_url.contains("127.0.0.1")
                        && !remote.canonical_url.contains("localhost"))
                    .then_some(remote.canonical_url.clone());
                    let endpoints = umh_networking::DiscoveryEndpoints {
                        tailscale: remote.tailscale.recommended_url,
                        lan: remote.lan_url,
                        relay: remote.relay_url,
                        public_url: canonical,
                    };
                    if endpoints.has_any() {
                        match umh_networking::register_hub_with_worker(
                            &worker_url,
                            &disc_state.device_keypair,
                            &hub_code,
                            endpoints,
                            Some(heartbeat_secs.saturating_mul(3).max(3600)),
                        )
                        .await
                        {
                            Ok(_) => {
                                info!(hub_code = %hub_code, "Published signed Hub endpoints to Discovery Worker")
                            }
                            Err(e) => {
                                warn!(hub_code = %hub_code, error = %e, "Discovery Worker registration heartbeat failed")
                            }
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(heartbeat_secs)).await;
                }
            });
        } else if !raw_worker_url.trim().is_empty() {
            warn!(
                worker_url = %raw_worker_url,
                "Ignoring invalid UMH_DISCOVERY_WORKER_URL (expected http:// or https://)"
            );
        }
    }

    if cli.agent_mode {
        if let Some(hub_url) = cli.agent_hub_url.clone() {
            let watched_roots: Vec<AgentWatchedRoot> = if cli.agent_watch_dirs.is_empty() {
                state
                    .storage_manager
                    .list_roots()
                    .into_iter()
                    .map(|r| AgentWatchedRoot {
                        root_id: r.root_id,
                        root_name: r.name,
                        local_path: std::path::PathBuf::from(r.canonical_host_path),
                    })
                    .collect()
            } else {
                cli.agent_watch_dirs
                    .iter()
                    .map(AgentWatchedRoot::from_path)
                    .collect()
            };

            let tailscale_node = if cli.agent_tailscale_mtls {
                let ra = umh_api::routes::remote_access::collect_remote_access_status(&state).await;
                ra.tailscale.dns_name
            } else {
                None
            };

            let agent_name = cli
                .node_name
                .clone()
                .unwrap_or_else(|| format!("umh-agent-{}", env::consts::OS));
            let agent_cfg = agent::StorageAgentConfig {
                hub_url,
                pair_code: cli.agent_pair_code.clone(),
                agent_name,
                advertise_endpoint: cli.advertise_url.clone(),
                tailscale_node,
                watched_roots,
                heartbeat_interval_secs: cli.agent_heartbeat_secs,
            };
            agent::spawn_storage_agent_supervisor(
                agent_cfg,
                std::sync::Arc::clone(&state.device_keypair),
                data_host_dir.to_path_buf(),
            );
        } else {
            warn!("umh-host started with --role StorageAgent without --hub <URL> or UMH_HUB_URL; passive StorageNode API active only");
        }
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

fn backup_filename_from_result(res: &EncryptedBackupResult) -> String {
    res.archive_path
        .as_deref()
        .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("umh_backup_{}.umh-backup.enc", res.created_at_utc_ms))
}

async fn run_backup_snapshot_with_r2(
    state: &AppState,
    passphrase: &str,
    backup_dir: &Path,
    retention_count: usize,
    r2_client: Option<&R2BackupClient>,
) -> Result<(EncryptedBackupResult, Option<R2BackupPushReport>), String> {
    let local = umh_api::create_encrypted_host_backup(
        state,
        passphrase,
        Some(backup_dir),
        BackupKdfParams::default(),
        retention_count,
    )
    .await
    .map_err(|e| format!("Encrypted backup creation failed: {e}"))?;

    let r2_report = match r2_client {
        Some(client) => {
            let filename = backup_filename_from_result(&local);
            let pushed = client
                .upload_encrypted_backup_and_prune(&filename, &local.archive_bytes)
                .await
                .map_err(|e| format!("Encrypted backup R2 upload/prune failed: {e}"))?;
            Some(pushed)
        }
        None => None,
    };

    Ok((local, r2_report))
}

fn spawn_host_backup_scheduler(
    state: AppState,
    config: BackupScheduleConfig,
    r2_client: Option<R2BackupClient>,
) {
    let Some(r2) = r2_client else {
        umh_api::spawn_backup_scheduler(state, config);
        return;
    };

    if !config.enabled {
        return;
    }

    let Some(passphrase) = config.passphrase.clone() else {
        warn!(
            "UMH_BACKUP_ENABLED=true but neither UMH_BACKUP_PASSPHRASE nor UMH_BACKUP_PASSPHRASE_FILE is configured; refusing unencrypted scheduled backups"
        );
        return;
    };

    let backup_dir = config.backup_dir.clone();
    let interval_secs = config.interval_secs;
    let retention = config.retention_count;
    info!(
        interval_secs,
        retention,
        r2_bucket = %r2.config().bucket,
        r2_prefix = %r2.config().prefix,
        r2_retention = r2.config().retention_count,
        backup_dir = %backup_dir.display(),
        "Starting encrypted backup scheduler with Cloudflare R2 UMHENCB1 push"
    );

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(30)).await;
        let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
        loop {
            ticker.tick().await;
            match run_backup_snapshot_with_r2(
                &state,
                &passphrase,
                &backup_dir,
                retention,
                Some(&r2),
            )
            .await
            {
                Ok((local, Some(pushed))) => {
                    info!(
                        bundle_id = %local.bundle_id,
                        object_key = %pushed.object_key,
                        uploaded_bytes = pushed.uploaded_bytes,
                        retained_count = pushed.retained_count,
                        pruned = ?pushed.pruned_keys,
                        "Scheduled encrypted UMHENCB1 backup pushed to R2"
                    );
                }
                Ok((local, None)) => {
                    info!(
                        bundle_id = %local.bundle_id,
                        size_bytes = local.size_bytes,
                        "Scheduled encrypted UMHENCB1 backup created locally"
                    );
                }
                Err(err) => {
                    error!(error = %err, "Scheduled encrypted R2 backup cycle failed");
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{run_backup_snapshot_with_r2, run_healthcheck};
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener as TokioTcpListener,
        sync::Mutex,
    };
    use umh_api::{ApiServerConfig, AppState};
    use umh_crypto::{
        is_encrypted_backup_archive, DeviceIdentityKeypair, R2BackupClient, R2BackupConfig,
    };
    use umh_storage::db::SqliteDb;

    #[test]
    fn healthcheck_succeeds_on_200_and_fails_on_503_or_closed() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let handle = std::thread::spawn(move || {
            for status in ["HTTP/1.1 200 OK", "HTTP/1.1 503 Service Unavailable"] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut req_buf = [0u8; 256];
                let _ = stream.read(&mut req_buf);
                let body = format!("{status}\r\nContent-Length: 2\r\n\r\nok");
                let _ = stream.write_all(body.as_bytes());
            }
        });

        assert!(run_healthcheck(&addr.to_string()));
        assert!(!run_healthcheck(&addr.to_string()));
        assert!(!run_healthcheck("127.0.0.1:1"));
        handle.join().unwrap();
    }

    type MockS3Store = Arc<Mutex<BTreeMap<String, (Vec<u8>, String)>>>;

    #[tokio::test]
    async fn backup_snapshot_with_r2_pushes_encrypted_umhencb1_archive_and_prunes() {
        let listener = TokioTcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock S3");
        let addr = listener.local_addr().expect("addr");
        let store: MockS3Store = Arc::new(Mutex::new(BTreeMap::new()));
        store.lock().await.insert(
            "backups/umh_backup_0001.umh-backup.enc".to_string(),
            (
                b"UMHENCB1_OLD_SNAPSHOT".to_vec(),
                "2026-12-01T00:00:00.000Z".to_string(),
            ),
        );
        let store_bg = Arc::clone(&store);

        tokio::spawn(async move {
            let mut seq = 10u64;
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let store_req = Arc::clone(&store_bg);
                let my_seq = seq;
                seq += 1;
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let header_end;
                    loop {
                        let Ok(n) = stream.read(&mut chunk).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = pos + 4;
                            break;
                        }
                    }
                    let hdr = String::from_utf8_lossy(&buf[..header_end]).to_string();
                    let cl = hdr
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            if k.trim().eq_ignore_ascii_case("content-length") {
                                v.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0);
                    while buf.len() < header_end + cl {
                        let Ok(n) = stream.read(&mut chunk).await else {
                            break;
                        };
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                    }
                    let req_line = hdr.lines().next().unwrap_or("");
                    let mut parts = req_line.split_whitespace();
                    let method = parts.next().unwrap_or("");
                    let target = parts.next().unwrap_or("").split('?').next().unwrap_or("");

                    match method {
                        "GET" => {
                            let map = store_req.lock().await;
                            let mut contents = String::new();
                            for (k, (b, m)) in map.iter() {
                                contents.push_str(&format!(
                                    "<Contents><Key>{k}</Key><LastModified>{m}</LastModified><Size>{}</Size></Contents>",
                                    b.len()
                                ));
                            }
                            let body = format!("<ListBucketResult>{contents}</ListBucketResult>");
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
                                body.len(),
                                body
                            );
                            let _ = stream.write_all(resp.as_bytes()).await;
                        }
                        "PUT" => {
                            let key = target.trim_start_matches("/umh-host-backups/").to_string();
                            let body = buf[header_end..header_end + cl].to_vec();
                            let modified = format!("2026-12-12T12:00:{my_seq:02}.000Z");
                            store_req.lock().await.insert(key, (body, modified));
                            let _ = stream
                                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                                .await;
                        }
                        "DELETE" => {
                            let key = target.trim_start_matches("/umh-host-backups/");
                            store_req.lock().await.remove(key);
                            let _ = stream
                                .write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
                                .await;
                        }
                        _ => {}
                    }
                });
            }
        });

        let temp_dir = std::env::temp_dir().join(format!(
            "umh_host_r2_backup_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&temp_dir).expect("create temp host dir");
        let db = SqliteDb::open_file(&temp_dir.join("umh.db"))
            .await
            .expect("open sqlite");
        let state = AppState::new(
            ApiServerConfig::default(),
            DeviceIdentityKeypair::generate(),
            Some(db),
        )
        .with_data_dir(&temp_dir);
        let backup_dir = temp_dir.join("backups");

        let r2_client = R2BackupClient::new(R2BackupConfig {
            endpoint: format!("http://{addr}"),
            bucket: "umh-host-backups".to_string(),
            region: "auto".to_string(),
            access_key_id: "AKIAEXAMPLE".to_string(),
            secret_access_key: "SECRETEXAMPLE".to_string(),
            prefix: "backups/".to_string(),
            retention_count: 1,
            max_total_bytes: 10_000_000,
        });

        let (local, r2_opt) = run_backup_snapshot_with_r2(
            &state,
            "strong-recovery-passphrase",
            &backup_dir,
            2,
            Some(&r2_client),
        )
        .await
        .expect("backup + R2 push succeeds");

        assert!(local.verified);
        let r2 = r2_opt.expect("R2 report present");
        assert_eq!(r2.retained_count, 1);
        assert_eq!(
            r2.pruned_keys,
            vec!["backups/umh_backup_0001.umh-backup.enc".to_string()]
        );

        let guard = store.lock().await;
        assert_eq!(guard.len(), 1);
        let uploaded = &guard[&r2.object_key].0;
        assert!(is_encrypted_backup_archive(uploaded));

        drop(guard);
        drop(state);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
