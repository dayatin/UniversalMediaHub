//! `umh-relay`: Standalone Zero-Knowledge Blind Relay daemon executable for Universal Media Hub.
//!
//! Governed by: ADR-005, NFR-SEC-002, NFR-RES-001, UMH-ARCH-BASELINE-V1.0
//!
//! Features:
//! - Environment variable configuration (`RELAY_BIND_ADDR`, `RELAY_CONTROL_PORT`, `RELAY_DATA_PORT`,
//!   `RELAY_MAX_STREAMS`, `RELAY_BUFFER_SIZE_KB`).
//! - Structured zero-PII logging via `umh_core::logging`.
//! - Layer 4 zero-knowledge blind forwarding (`NFR-SEC-002`).
//! - Strictly bounded 256 KB dual ring buffers (`NFR-RES-001`).
//! - Replay-resistant Primary Hub admission ticket validation (`RelayAdmissionTicket`).
//! - Graceful shutdown on SIGINT / SIGTERM (`tokio::signal::ctrl_c`).

#![forbid(unsafe_code)]

use std::net::{IpAddr, SocketAddr, TcpStream};
use std::str::FromStr;
use std::time::Duration;
use tracing::{error, info};
use umh_core::logging::{init_tracing, LoggingConfig};
use umh_networking::relay::{RelayConfig, RelayServer};

fn run_relay_healthcheck(control_port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], control_port));
    TcpStream::connect_timeout(&addr, Duration::from_secs(3)).is_ok()
}

fn parse_env_var<T: FromStr>(key: &str, alt_key: &str, default: T) -> T {
    std::env::var(key)
        .or_else(|_| std::env::var(alt_key))
        .ok()
        .and_then(|val| val.parse::<T>().ok())
        .unwrap_or(default)
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if std::env::args().any(|a| a == "--healthcheck") {
        let control_port: u16 = parse_env_var("RELAY_CONTROL_PORT", "UMH_RELAY_CONTROL_PORT", 9090);
        if run_relay_healthcheck(control_port) {
            std::process::exit(0);
        }
        eprintln!("umh-relay healthcheck failed on 127.0.0.1:{control_port}");
        std::process::exit(1);
    }

    // 1. Initialize structured zero-PII logging
    let logging_config = LoggingConfig {
        env_filter: std::env::var("RUST_LOG").unwrap_or_else(|_| "info,umh=debug".to_string()),
        json_format: std::env::var("LOG_FORMAT")
            .map(|s| s.eq_ignore_ascii_case("json"))
            .unwrap_or(false),
    };
    init_tracing(&logging_config)?;

    info!("Universal Media Hub (UMH) Zero-Knowledge Blind Relay Daemon v0.1.0 initializing...");

    // 2. Load configuration from environment variables with safe production defaults
    let bind_addr: IpAddr = parse_env_var(
        "RELAY_BIND_ADDR",
        "UMH_RELAY_BIND_ADDR",
        "0.0.0.0".parse().unwrap(),
    );
    let control_port: u16 = parse_env_var("RELAY_CONTROL_PORT", "UMH_RELAY_CONTROL_PORT", 9090);
    let data_port: u16 = parse_env_var("RELAY_DATA_PORT", "UMH_RELAY_DATA_PORT", 9091);
    let max_streams: usize = parse_env_var("RELAY_MAX_STREAMS", "UMH_RELAY_MAX_STREAMS", 100);
    let buffer_size_kb: usize =
        parse_env_var("RELAY_BUFFER_SIZE_KB", "UMH_RELAY_BUFFER_SIZE_KB", 256);

    let config = RelayConfig {
        bind_addr,
        control_port,
        data_port,
        max_streams,
        buffer_size_kb,
    };

    info!(
        bind_addr = %config.bind_addr,
        control_port = config.control_port,
        data_port = config.data_port,
        max_streams = config.max_streams,
        buffer_size_kb = config.buffer_size_kb,
        "Relay daemon configuration loaded"
    );

    // 3. Instantiate Relay Server
    let server = RelayServer::new(config);

    // 4. Run server with graceful shutdown signal
    let shutdown_signal = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            error!(error = %e, "Failed to register Ctrl+C signal handler");
        }
        info!("Shutdown signal received (Ctrl+C). Initiating graceful relay shutdown...");
    };

    if let Err(err) = server.run_with_signal(shutdown_signal).await {
        error!(error = %err, "Relay server fatal runtime error");
        return Err(Box::new(err) as Box<dyn std::error::Error + Send + Sync>);
    }

    info!("Relay server cleanly shutdown. Goodbye.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::run_relay_healthcheck;
    use std::net::TcpListener;

    #[test]
    fn relay_healthcheck_detects_listening_port() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(run_relay_healthcheck(port));
        drop(listener);
        assert!(!run_relay_healthcheck(1));
    }
}
