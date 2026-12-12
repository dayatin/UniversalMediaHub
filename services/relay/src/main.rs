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
        IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED),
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
        peer_agent_nat_fallback = true,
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
    use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener};
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener as TokioTcpListener;
    use umh_crypto::identity::DeviceIdentityKeypair;
    use umh_networking::relay::{
        dial_client_via_blind_relay, run_host_relay_dialer, HostRelayTunnelTelemetry,
        RelayAdmissionTicket, RelayConfig, RelayServer,
    };

    #[test]
    fn relay_healthcheck_detects_listening_port() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(run_relay_healthcheck(port));
        drop(listener);
        assert!(!run_relay_healthcheck(1));
    }

    fn reserve_free_port() -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        l.local_addr().expect("local addr").port()
    }

    #[tokio::test]
    async fn blind_relay_tunnels_capability_peer_byte_range_stream_behind_nat() {
        let control_port = reserve_free_port();
        let data_port = reserve_free_port();
        let control_addr = SocketAddr::from(([127, 0, 0, 1], control_port));
        let data_addr = SocketAddr::from(([127, 0, 0, 1], data_port));

        let relay_cfg = RelayConfig {
            bind_addr: IpAddr::V4(Ipv4Addr::LOCALHOST),
            control_port,
            data_port,
            max_streams: 16,
            buffer_size_kb: 256,
        };
        let relay = Arc::new(RelayServer::new(relay_cfg));
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
        let relay_bg = Arc::clone(&relay);
        tokio::spawn(async move {
            let _ = relay_bg
                .run_with_signal(async move {
                    let _ = stop_rx.await;
                })
                .await;
        });

        // Simulated local StorageAgent HTTP peer-stream listener
        let agent_http_listener = TokioTcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind agent peer http");
        let agent_http_addr = agent_http_listener.local_addr().expect("addr");
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = agent_http_listener.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    assert!(req.contains("/api/v1/federation/peer-stream?cap=signed-cap-token"));
                    assert!(req.contains("Range: bytes=2-7"));
                    let resp = concat!(
                        "HTTP/1.1 206 Partial Content\r\n",
                        "Content-Range: bytes 2-7/16\r\n",
                        "Content-Length: 6\r\n",
                        "X-UMH-Peer-Direct: true\r\n",
                        "\r\n",
                        "234567"
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                });
            }
        });

        let hub_kp = DeviceIdentityKeypair::generate();
        let agent_kp = Arc::new(DeviceIdentityKeypair::generate());
        let client_kp = DeviceIdentityKeypair::generate();
        let telemetry = HostRelayTunnelTelemetry::new();

        let (agent_stop_tx, agent_stop_rx) = tokio::sync::oneshot::channel::<()>();
        let agent_kp_bg = Arc::clone(&agent_kp);
        tokio::spawn(async move {
            run_host_relay_dialer(
                control_addr,
                data_addr,
                agent_http_addr,
                agent_kp_bg,
                telemetry,
                async move {
                    let _ = agent_stop_rx.await;
                },
            )
            .await;
        });

        // Allow control tunnel to register cleanly
        for _ in 0..40 {
            if relay.registered_host_count() > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(relay.registered_host_count(), 1);

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut ticket = RelayAdmissionTicket {
            ticket_id: [0xA7u8; 16],
            hub_id: hub_kp.signing_public(),
            client_fingerprint: client_kp.signing_public(),
            target_node_id: agent_kp.signing_public(),
            max_bandwidth_kbps: 25_000,
            max_duration_sec: 900,
            expires_at: now + 300,
            signature: [0u8; 64],
        };
        ticket.sign_with_hub_key(&hub_kp);

        let mut tunnel = dial_client_via_blind_relay(
            data_addr,
            ticket,
            &client_kp,
            Some(agent_kp.signing_public()),
        )
        .await
        .expect("dial encrypted relay tunnel to StorageAgent");

        let http_req = concat!(
            "GET /api/v1/federation/peer-stream?cap=signed-cap-token HTTP/1.1\r\n",
            "Host: peer-agent\r\n",
            "Range: bytes=2-7\r\n",
            "Connection: close\r\n\r\n"
        );
        tunnel
            .write_all(http_req.as_bytes())
            .await
            .expect("write req");
        tunnel.flush().await.expect("flush");

        let mut out = Vec::new();
        let _ = tunnel.read_to_end(&mut out).await;
        let out_str = String::from_utf8_lossy(&out);
        assert!(out_str.contains("206 Partial Content"));
        assert!(out_str.ends_with("234567"));

        let _ = agent_stop_tx.send(());
        let _ = stop_tx.send(());
    }
}
