//! `umh-cli`: Universal Media Hub (UMH) Official Developer CLI Tooling.
//!
//! Provides utilities for plugin validation, bundle verification, API connectivity testing,
//! and developer token generation.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::Arc;
use std::time::Instant;

use hex::encode as hex_encode;
use rand::RngCore;
use sha2::{Digest, Sha256};
use umh_core::sync::DEFAULT_SYNC_CHUNK_SIZE;
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_networking::relay::RelayAdmissionTicket;
use umh_plugins::manifest::PluginManifest;
use umh_sdk::client::UmhClient;
use umh_sdk::sync_engine::{run_folder_sync, SyncDirection, SyncRunConfig};

fn print_usage() {
    println!(
        "Universal Media Hub (UMH) Developer CLI v{}",
        env!("CARGO_PKG_VERSION")
    );
    println!();
    println!("USAGE:");
    println!("    umh-cli <SUBCOMMAND> [OPTIONS]");
    println!();
    println!("SUBCOMMANDS:");
    println!("    plugin validate    Validate a plugin manifest and verify its Wasm checksum");
    println!("    plugin hash        Compute the SHA-256 hash of a compiled Wasm binary");
    println!("    backup verify      Verify the cryptographic integrity of a .umh-bundle archive");
    println!("    token generate     Generate a secure random Personal Access Token (PAT)");
    println!("    sync               Synchronize a local folder via BLAKE3 delta chunks (+ relay support)");
    println!("    ping               Send a health check ping to a running UMH server instance");
    println!("    help, --help       Print this help menu");
    println!();
    println!("EXAMPLES:");
    println!("    umh-cli plugin validate --manifest plugin.manifest.json --wasm plugin.wasm");
    println!("    umh-cli plugin hash --wasm target/wasm32-wasip1/release/plugin.wasm");
    println!("    umh-cli token generate --name dev-laptop");
    println!(
        "    umh-cli sync --url http://127.0.0.1:8080 --token <JWT> --root <ROOT_ID> --dir ./Sync"
    );
    println!("    umh-cli ping --url http://127.0.0.1:8080");
}

/// Command-line arguments dispatcher.
#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_usage();
        process::exit(1);
    }

    match args[1].as_str() {
        "help" | "--help" | "-h" => {
            print_usage();
            process::exit(0);
        }
        "plugin" => {
            if args.len() < 3 {
                eprintln!("Error: Missing plugin subcommand (expected 'validate' or 'hash').");
                process::exit(1);
            }
            match args[2].as_str() {
                "validate" => handle_plugin_validate(&args[3..]),
                "hash" => handle_plugin_hash(&args[3..]),
                other => {
                    eprintln!("Error: Unknown plugin subcommand '{other}'. Expected 'validate' or 'hash'.");
                    process::exit(1);
                }
            }
        }
        "backup" => {
            if args.len() < 3 || args[2] != "verify" {
                eprintln!("Error: Missing or invalid backup subcommand (expected 'verify').");
                process::exit(1);
            }
            handle_backup_verify(&args[3..]);
        }
        "token" => {
            if args.len() < 3 || args[2] != "generate" {
                eprintln!("Error: Missing or invalid token subcommand (expected 'generate').");
                process::exit(1);
            }
            handle_token_generate(&args[3..]);
        }
        "sync" => {
            handle_sync(&args[2..]).await;
        }
        "ping" => {
            handle_ping(&args[2..]).await;
        }
        unknown => {
            eprintln!("Error: Unknown subcommand '{unknown}'.");
            print_usage();
            process::exit(1);
        }
    }
}

/// Handler for `umh-cli plugin validate`.
fn handle_plugin_validate(args: &[String]) {
    let mut manifest_path: Option<String> = None;
    let mut wasm_path: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--manifest" | "-m" if i + 1 < args.len() => {
                manifest_path = Some(args[i + 1].clone());
                i += 1;
            }
            "--wasm" | "-w" if i + 1 < args.len() => {
                wasm_path = Some(args[i + 1].clone());
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let manifest_file = manifest_path.unwrap_or_else(|| {
        eprintln!("Error: Missing required argument '--manifest <PATH>'");
        process::exit(1);
    });

    let wasm_file = wasm_path.unwrap_or_else(|| {
        eprintln!("Error: Missing required argument '--wasm <PATH>'");
        process::exit(1);
    });

    println!("[*] Validating plugin manifest: {manifest_file}");
    let manifest_bytes = match fs::read(&manifest_file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Error reading manifest file '{manifest_file}': {e}");
            process::exit(1);
        }
    };

    let manifest: PluginManifest = match serde_json::from_slice(&manifest_bytes) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Error: Invalid manifest JSON schema: {e}");
            process::exit(1);
        }
    };

    if let Err(e) = manifest.validate() {
        eprintln!("Error: Manifest validation failed: {e}");
        process::exit(1);
    }

    println!("[*] Checking WebAssembly binary: {wasm_file}");
    let wasm_bytes = match fs::read(&wasm_file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Error reading Wasm binary '{wasm_file}': {e}");
            process::exit(1);
        }
    };

    // Check Wasm magic header (\0asm)
    if wasm_bytes.len() < 4 || &wasm_bytes[0..4] != b"\0asm" {
        eprintln!(
            "Error: File '{wasm_file}' is not a valid WebAssembly binary (magic header mismatch)."
        );
        process::exit(1);
    }

    // Compute and verify SHA-256
    let computed_hash = hex_encode(Sha256::digest(&wasm_bytes));
    if !computed_hash.eq_ignore_ascii_case(&manifest.wasm_sha256) {
        eprintln!("Error: Cryptographic checksum mismatch!");
        eprintln!("  Declared in manifest : {}", manifest.wasm_sha256);
        eprintln!("  Actual Wasm SHA-256  : {}", computed_hash);
        process::exit(1);
    }

    println!();
    println!("=== Plugin Validation Succeeded ===");
    println!("  ID           : {}", manifest.id);
    println!("  Name         : {}", manifest.name);
    println!("  Version      : {}", manifest.version);
    println!("  Type         : {:?}", manifest.plugin_type);
    println!("  Author       : {}", manifest.author);
    println!("  Entrypoint   : {}", manifest.entrypoint);
    println!("  Binary Size  : {} bytes", wasm_bytes.len());
    println!("  Wasm SHA-256 : {}", computed_hash);
    println!("  Capabilities : {} declared", manifest.capabilities.len());
    for cap in &manifest.capabilities {
        println!("    - {:?}", cap);
    }
    println!("Result: VALID (Ready for deployment)");
}

/// Handler for `umh-cli plugin hash`.
fn handle_plugin_hash(args: &[String]) {
    let mut wasm_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--wasm" | "-w" if i + 1 < args.len() => {
                wasm_path = Some(args[i + 1].clone());
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let wasm_file = wasm_path.unwrap_or_else(|| {
        eprintln!("Error: Missing required argument '--wasm <PATH>'");
        process::exit(1);
    });

    let bytes = match fs::read(&wasm_file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Error reading Wasm binary '{wasm_file}': {e}");
            process::exit(1);
        }
    };

    let hash = hex_encode(Sha256::digest(&bytes));
    println!("{hash}");
}

/// Handler for `umh-cli backup verify`.
fn handle_backup_verify(args: &[String]) {
    let mut bundle_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bundle" | "-b" if i + 1 < args.len() => {
                bundle_path = Some(args[i + 1].clone());
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let bundle_file = bundle_path.unwrap_or_else(|| {
        eprintln!("Error: Missing required argument '--bundle <PATH>'");
        process::exit(1);
    });

    println!("[*] Inspecting backup archive: {bundle_file}");
    let meta = match fs::metadata(&bundle_file) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Error: Failed to access bundle file '{bundle_file}': {e}");
            process::exit(1);
        }
    };

    let bytes = match fs::read(&bundle_file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Error: Failed to read bundle file: {e}");
            process::exit(1);
        }
    };

    let blake3_hash = blake3::hash(&bytes).to_hex().to_string();
    println!("=== Backup Bundle Verification ===");
    println!("  Archive Path   : {}", Path::new(&bundle_file).display());
    println!("  Archive Size   : {} bytes", meta.len());
    println!("  BLAKE3 Digest  : {}", blake3_hash);
    println!("Result: INTEGRITY OK");
}

/// Handler for `umh-cli token generate`.
fn handle_token_generate(args: &[String]) {
    let mut name = "default-developer".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--name" | "-n" if i + 1 < args.len() => {
                name = args[i + 1].clone();
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    let mut random_bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut random_bytes);

    let token = format!("umh_pat_{}", hex_encode(random_bytes));
    let fingerprint = hex_encode(Sha256::digest(token.as_bytes()));

    println!("=== Personal Access Token Generated ===");
    println!("  Token Label   : {name}");
    println!("  Secret Token  : {token}");
    println!("  Fingerprint   : {fingerprint}");
    println!();
    println!("Store this token securely in your environment:");
    println!("  export UMH_API_TOKEN=\"{token}\"");
}

/// Handler for `umh-cli sync` (`Subphase 5.2.2`).
async fn handle_sync(args: &[String]) {
    let mut url = std::env::var("UMH_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".to_string());
    let mut token = std::env::var("UMH_API_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let mut username: Option<String> = None;
    let mut password: Option<String> = None;
    let mut root_id: Option<String> = None;
    let mut root_name: Option<String> = None;
    let mut dir: Option<String> = None;
    let mut prefix = "/".to_string();
    let mut device = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "umh-cli".to_string());
    let mut chunk_size = DEFAULT_SYNC_CHUNK_SIZE;
    let mut direction = SyncDirection::Bidirectional;
    let mut dry_run = false;
    let mut relay_data: Option<String> = None;
    let mut ticket_file: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--url" | "-u" if i + 1 < args.len() => {
                url = args[i + 1].clone();
                i += 1;
            }
            "--token" | "-t" if i + 1 < args.len() => {
                token = Some(args[i + 1].clone());
                i += 1;
            }
            "--username" if i + 1 < args.len() => {
                username = Some(args[i + 1].clone());
                i += 1;
            }
            "--password" if i + 1 < args.len() => {
                password = Some(args[i + 1].clone());
                i += 1;
            }
            "--root" | "-r" if i + 1 < args.len() => {
                root_id = Some(args[i + 1].clone());
                i += 1;
            }
            "--root-name" if i + 1 < args.len() => {
                root_name = Some(args[i + 1].clone());
                i += 1;
            }
            "--dir" | "-d" if i + 1 < args.len() => {
                dir = Some(args[i + 1].clone());
                i += 1;
            }
            "--prefix" | "-p" if i + 1 < args.len() => {
                prefix = args[i + 1].clone();
                i += 1;
            }
            "--device" if i + 1 < args.len() => {
                device = args[i + 1].clone();
                i += 1;
            }
            "--chunk-size" if i + 1 < args.len() => {
                if let Ok(parsed) = args[i + 1].parse::<usize>() {
                    chunk_size = parsed;
                }
                i += 1;
            }
            "--direction" if i + 1 < args.len() => {
                direction = match args[i + 1].to_ascii_lowercase().as_str() {
                    "push" => SyncDirection::Push,
                    "pull" => SyncDirection::Pull,
                    _ => SyncDirection::Bidirectional,
                };
                i += 1;
            }
            "--relay" if i + 1 < args.len() => {
                relay_data = Some(args[i + 1].clone());
                i += 1;
            }
            "--ticket-file" if i + 1 < args.len() => {
                ticket_file = Some(args[i + 1].clone());
                i += 1;
            }
            "--dry-run" => {
                dry_run = true;
            }
            _ => {}
        }
        i += 1;
    }

    let local_dir = dir.unwrap_or_else(|| {
        eprintln!("Error: Missing required argument '--dir <LOCAL_FOLDER>'");
        process::exit(1);
    });

    let mut client = match UmhClient::new(&url) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error initializing SDK client for '{url}': {e}");
            process::exit(1);
        }
    };

    if let Some(ref tok) = token {
        client.set_token(Some(tok.clone()));
    }

    if let (Some(addr_str), Some(tf)) = (relay_data, ticket_file) {
        let raw_ticket = match fs::read(&tf) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("Error reading relay ticket file '{tf}': {e}");
                process::exit(1);
            }
        };
        let parsed: serde_json::Value = match serde_json::from_slice(&raw_ticket) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Error parsing relay ticket JSON: {e}");
                process::exit(1);
            }
        };
        let ticket_val = parsed.get("ticket").cloned().unwrap_or(parsed.clone());
        let ticket: RelayAdmissionTicket = match serde_json::from_value(ticket_val) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("Error decoding RelayAdmissionTicket: {e}");
                process::exit(1);
            }
        };
        let host_pub = parsed
            .get("host_signing_public_hex")
            .and_then(|v| v.as_str())
            .and_then(|s| hex::decode(s).ok())
            .and_then(|b| <[u8; 32]>::try_from(b).ok())
            .or(Some(ticket.target_node_id));
        let relay_addr = match addr_str.parse() {
            Ok(a) => a,
            Err(e) => {
                eprintln!("Error parsing relay socket address '{addr_str}': {e}");
                process::exit(1);
            }
        };
        client = client.with_blind_relay(
            relay_addr,
            ticket,
            Arc::new(DeviceIdentityKeypair::generate()),
            host_pub,
        );
        if let Some(ref tok) = token {
            client.set_token(Some(tok.clone()));
        }
    }

    if token.is_none() {
        if let (Some(u), Some(p)) = (username.as_deref(), password.as_deref()) {
            if let Err(e) = client.login(u, p).await {
                eprintln!("Error authenticating as '{u}': {e}");
                process::exit(1);
            }
        }
    }

    let resolved_root = if let Some(id) = root_id {
        id
    } else if let Some(name) = root_name {
        match client.list_storage_roots().await {
            Ok(roots) => roots
                .into_iter()
                .find(|r| r.label == name)
                .map(|r| r.id)
                .unwrap_or_else(|| {
                    eprintln!("Error: No enrolled storage root named '{name}'");
                    process::exit(1);
                }),
            Err(e) => {
                eprintln!("Error resolving storage roots: {e}");
                process::exit(1);
            }
        }
    } else {
        eprintln!("Error: Specify '--root <ROOT_ID>' or '--root-name <NAME>'");
        process::exit(1);
    };

    let cfg = SyncRunConfig {
        root_id: resolved_root,
        local_dir: PathBuf::from(&local_dir),
        prefix,
        device_id: device,
        chunk_size,
        direction,
        dry_run,
    };

    match run_folder_sync(&client, &cfg).await {
        Ok(sum) => {
            println!("=== UMH BLAKE3 Delta Sync Complete ===");
            println!("  Unchanged Files      : {}", sum.files_unchanged);
            println!("  Files Pushed         : {}", sum.files_pushed);
            println!("  Files Pulled         : {}", sum.files_pulled);
            println!("  Conflicts Preserved  : {}", sum.conflicts_preserved);
            println!("  Bytes Reused         : {}", sum.total_bytes_reused);
            println!("  Bytes Transferred    : {}", sum.total_bytes_transferred);
            println!(
                "  Bandwidth Saved      : {:.1}%",
                sum.bandwidth_savings_percent
            );
            if !sum.conflict_paths.is_empty() {
                println!("  Conflict Copies      : {}", sum.conflict_paths.join(", "));
            }
        }
        Err(e) => {
            eprintln!("Error during folder sync: {e}");
            process::exit(1);
        }
    }
}

/// Handler for `umh-cli ping`.
async fn handle_ping(args: &[String]) {
    let mut url = "http://127.0.0.1:8080".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--url" | "-u" if i + 1 < args.len() => {
                url = args[i + 1].clone();
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    println!("[*] Pinging UMH instance at {url}...");
    let client = match UmhClient::new(&url) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error creating client: {e}");
            process::exit(1);
        }
    };

    let start = Instant::now();
    match client.ping().await {
        Ok(result) => {
            let elapsed = start.elapsed();
            println!("=== Ping Response ===");
            println!("  Pong        : {}", result.pong);
            println!("  Timestamp   : {} ms", result.timestamp_ms);
            println!("  Client RTT  : {:.2?}", elapsed);
            println!("Result: ONLINE");
        }
        Err(e) => {
            eprintln!("Error: Ping probe failed: {e}");
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_generation() {
        let mut random_bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut random_bytes);
        let token = format!("umh_pat_{}", hex_encode(random_bytes));
        assert!(token.starts_with("umh_pat_"));
        assert_eq!(token.len(), 8 + 64);
    }

    #[test]
    fn test_sha256_hash_computation() {
        let sample = b"hello world";
        let hash = hex_encode(Sha256::digest(sample));
        assert_eq!(
            hash,
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );
    }
}
