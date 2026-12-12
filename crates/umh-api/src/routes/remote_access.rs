//! Visual Remote Access Diagnostics & Canonical Domain Persistence (`FR-HOST-001`, `FR-NET-001`, `FR-ADM-001`).

#![forbid(unsafe_code)]

use crate::{
    middleware::{
        auth::{RequireAdmin, RequireSuperAdmin},
        error::ApiErrorResponse,
    },
    routes::admin::record_admin_audit_persisted,
    state::AppState,
};
use axum::{
    extract::State,
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use umh_crypto::audit::{AuditEventType, AuditOutcome};

const SETTINGS_FILENAME: &str = "remote_access.json";

/// Persisted canonical remote access configuration stored inside `UMH_DATA_DIR/remote_access.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RemoteAccessSettings {
    /// Canonical Hub base URL (e.g. `https://daya.tail393c57.ts.net` or `https://media.yourdomain.com`).
    pub public_url: Option<String>,
    /// Preferred mode label (`tailscale`, `cloudflare`, `proxy`, `lan`).
    pub preferred_mode: Option<String>,
    /// Additional allowed Web UI origins (e.g. Cloudflare Pages `https://universalmediahub.pages.dev`).
    #[serde(default)]
    pub allowed_web_origins: Vec<String>,
    /// Epoch seconds when settings were last updated.
    pub updated_at_epoch_secs: u64,
}

/// Live Tailscale CLI & Serve diagnostic snapshot for the local host.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TailscaleDiagnostics {
    /// Whether the `tailscale` CLI binary is available on this host.
    pub installed: bool,
    /// Whether Tailscale daemon reports `BackendState == "Running"`.
    pub running: bool,
    /// Tailscale backend state string (`Running`, `Stopped`, `NeedsLogin`, etc.).
    pub backend_state: String,
    /// Tailscale MagicDNS hostname without trailing dot (e.g. `daya.tail393c57.ts.net`).
    pub dns_name: Option<String>,
    /// Primary Tailscale IPv4 address (e.g. `100.114.101.2`).
    pub tailscale_ip: Option<String>,
    /// Whether HTTPS Certificates (`CertDomains`) are enabled on the tailnet.
    pub https_certs_enabled: bool,
    /// Whether `tailscale serve` is currently forwarding HTTPS/HTTP to our Hub port.
    pub serve_active: bool,
    /// Recommended constant URL over Tailscale (`https://<dns_name>` when HTTPS is ready).
    pub recommended_url: Option<String>,
    /// Direct link to Tailscale Admin DNS & HTTPS Certificate settings.
    pub admin_dns_url: String,
    /// Any daemon health warnings reported by `tailscale status`.
    pub health_warnings: Vec<String>,
}

/// Full visual diagnostics report for Web UI and onboarding wizards.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteAccessStatus {
    /// Currently configured canonical Hub base URL used in pairing links and federation.
    pub canonical_url: String,
    /// Active access strategy (`tailscale`, `cloudflare`, `proxy`, `lan`).
    pub preferred_mode: String,
    /// Socket bind address (`127.0.0.1:8080` or `0.0.0.0:8080`).
    pub bind_addr: String,
    /// True if bound to all interfaces (`0.0.0.0`) or non-loopback IP so LAN devices can connect directly.
    pub is_lan_exposed: bool,
    /// Local Wi-Fi / LAN URL (`http://<LAN-IP>:<port>`) if detectable.
    pub lan_url: Option<String>,
    /// Loopback URL (`http://127.0.0.1:<port>`).
    pub localhost_url: String,
    /// Live Tailscale host diagnostics.
    pub tailscale: TailscaleDiagnostics,
    /// True if outbound blind relay forwarding is configured (`UMH_RELAY_URL`).
    pub relay_enabled: bool,
    /// Optional configured relay URL.
    pub relay_url: Option<String>,
    /// Best ready-to-use client domain/URL across devices.
    pub recommended_client_url: String,
    /// Additional allowed browser web origins permitted via CORS (e.g., Cloudflare Pages domains).
    pub allowed_web_origins: Vec<String>,
    /// Actionable guided setup hints tailored to the current host state.
    pub setup_steps: Vec<String>,
}

/// Request payload for `PUT /api/v1/admin/remote-access`.
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateRemoteAccessRequest {
    /// Canonical Hub URL (`https://media.yourdomain.com` or `http://192.168.0.111:8080`).
    pub public_url: String,
    /// Optional preferred access mode (`tailscale`, `cloudflare`, `proxy`, `lan`).
    pub preferred_mode: Option<String>,
    /// Optional list of additional exact browser origins (e.g., `https://umh.yourdomain.com` or `https://umh-dayatin.pages.dev`). Wildcards are rejected.
    pub allowed_web_origins: Option<Vec<String>>,
}

/// Response returned by `POST /api/v1/admin/remote-access/apply-tailscale`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyTailscaleResponse {
    /// Whether `tailscale serve` succeeded.
    pub applied: bool,
    /// Command executed or suggested for Administrator execution.
    pub command: String,
    /// Diagnostic output message.
    pub message: String,
    /// Refreshed remote access status snapshot.
    pub status: RemoteAccessStatus,
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Normalizes a user-supplied HTTP/HTTPS domain or URL string, rejecting invalid schemes.
pub fn normalize_hub_url(raw: &str) -> Result<String, ApiErrorResponse> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(ApiErrorResponse::bad_request("Hub URL cannot be empty"));
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        let host_lower = trimmed
            .split('/')
            .next()
            .unwrap_or_default()
            .split(':')
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let is_local = host_lower == "localhost"
            || host_lower.starts_with("127.")
            || host_lower.starts_with("192.168.")
            || host_lower.starts_with("10.")
            || host_lower.ends_with(".local");
        if is_local {
            format!("http://{trimmed}")
        } else {
            format!("https://{trimmed}")
        }
    };

    let lower = candidate.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err(ApiErrorResponse::bad_request(
            "Hub URL must start with http:// or https://",
        ));
    }
    let after_scheme = candidate
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or_default();
    if after_scheme.is_empty() || after_scheme.starts_with('/') {
        return Err(ApiErrorResponse::bad_request("Hub URL must include a host"));
    }
    Ok(candidate.trim_end_matches('/').to_string())
}

/// Loads saved `remote_access.json` settings if present on disk.
pub fn load_settings(data_dir: &Path) -> Option<RemoteAccessSettings> {
    let path = data_dir.join(SETTINGS_FILENAME);
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Atomically persists `remote_access.json` into `data_dir`.
pub fn save_settings(
    data_dir: &Path,
    settings: &RemoteAccessSettings,
) -> Result<(), ApiErrorResponse> {
    std::fs::create_dir_all(data_dir).map_err(|e| {
        ApiErrorResponse::internal_error(format!("Failed creating data directory: {e}"))
    })?;
    let target = data_dir.join(SETTINGS_FILENAME);
    let tmp = data_dir.join(format!("{SETTINGS_FILENAME}.tmp"));
    let body = serde_json::to_string_pretty(settings).map_err(|e| {
        ApiErrorResponse::internal_error(format!("Failed serializing remote access config: {e}"))
    })?;
    std::fs::write(&tmp, body).map_err(|e| {
        ApiErrorResponse::internal_error(format!("Failed writing remote access config: {e}"))
    })?;
    std::fs::rename(&tmp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        ApiErrorResponse::internal_error(format!("Failed saving remote access config: {e}"))
    })?;
    Ok(())
}

/// Normalizes and validates an exact HTTP/HTTPS CORS origin (`scheme://host[:port]`), rejecting wildcards, paths, queries, or credentials.
pub fn normalize_exact_origin(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/').to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.contains('*') {
        return None;
    }
    let (scheme, rest) = if let Some(rest) = trimmed.strip_prefix("https://") {
        ("https", rest)
    } else {
        let rest = trimmed.strip_prefix("http://")?;
        ("http", rest)
    };
    if rest.is_empty()
        || rest.contains('/')
        || rest.contains('?')
        || rest.contains('#')
        || rest.contains('@')
        || rest.chars().any(char::is_whitespace)
    {
        return None;
    }
    Some(format!("{scheme}://{rest}"))
}

fn parse_env_origins_str(raw: &str) -> Vec<String> {
    raw.split(',').filter_map(normalize_exact_origin).collect()
}

/// Applies persisted canonical Hub URL and web CORS origins into `AppState` when booting.
pub fn apply_saved_settings_to_state(state: &AppState) {
    let env_public = std::env::var("UMH_PUBLIC_URL")
        .ok()
        .filter(|v| !v.trim().is_empty());
    if let Some(settings) = load_settings(&state.data_dir) {
        if let Some(url) = settings.public_url {
            if !url.trim().is_empty() && env_public.is_none() {
                if let Ok(mut guard) = state.federation_advertise_url.write() {
                    *guard = url;
                }
            }
        }
        if !settings.allowed_web_origins.is_empty() {
            if let Ok(mut guard) = state.allowed_web_origins.write() {
                for raw_origin in settings.allowed_web_origins {
                    if let Some(origin) = normalize_exact_origin(&raw_origin) {
                        if !guard.iter().any(|o| o.eq_ignore_ascii_case(&origin)) {
                            guard.push(origin);
                        }
                    }
                }
            }
        }
    }
}

/// Checks if an HTTP `Origin` header matches an explicit normalized allowlist (`allowed_origins` or `env_origins_raw`).
pub fn is_web_origin_permitted_with_env(
    origin: &str,
    allowed_origins: &[String],
    env_origins_raw: Option<&str>,
) -> bool {
    let Some(clean_origin) = normalize_exact_origin(origin) else {
        return false;
    };

    if allowed_origins
        .iter()
        .filter_map(|candidate| normalize_exact_origin(candidate))
        .any(|allowed| allowed == clean_origin)
    {
        return true;
    }

    if let Some(raw_env) = env_origins_raw {
        if parse_env_origins_str(raw_env)
            .into_iter()
            .any(|allowed| allowed == clean_origin)
        {
            return true;
        }
    }

    false
}

/// Checks if an HTTP `Origin` header matches explicitly allowlisted origins from state/config/`remote_access.json` or `UMH_ALLOWED_WEB_ORIGINS`.
pub fn is_web_origin_permitted(origin: &str, allowed_origins: &[String]) -> bool {
    let env_raw = std::env::var("UMH_ALLOWED_WEB_ORIGINS").ok();
    is_web_origin_permitted_with_env(origin, allowed_origins, env_raw.as_deref())
}

fn parse_port(bind_addr: &str) -> u16 {
    bind_addr
        .rsplit_once(':')
        .and_then(|(_, port)| port.parse::<u16>().ok())
        .unwrap_or(8080)
}

fn detect_lan_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    if ip.is_ipv4() && !ip.is_loopback() {
        Some(ip.to_string())
    } else {
        None
    }
}

async fn run_tailscale_json(args: &[&str]) -> Result<serde_json::Value, String> {
    let fut = tokio::process::Command::new("tailscale")
        .args(args)
        .output();
    let out = tokio::time::timeout(Duration::from_secs(2), fut)
        .await
        .map_err(|_| "tailscale command timed out".to_string())?
        .map_err(|e| format!("tailscale unavailable: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "tailscale returned non-zero status".to_string()
        } else {
            err
        });
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("Invalid tailscale JSON output: {e}"))
}

async fn probe_tailscale(port: u16) -> TailscaleDiagnostics {
    let admin_dns_url = "https://login.tailscale.com/admin/dns".to_string();
    let status_val = match run_tailscale_json(&["status", "--json"]).await {
        Ok(v) => v,
        Err(_) => {
            return TailscaleDiagnostics {
                installed: false,
                running: false,
                backend_state: "NotInstalledOrStopped".to_string(),
                admin_dns_url,
                ..Default::default()
            };
        }
    };

    let backend_state = status_val["BackendState"]
        .as_str()
        .unwrap_or("Unknown")
        .to_string();
    let running = backend_state == "Running";
    let dns_name = status_val["Self"]["DNSName"]
        .as_str()
        .map(|s| s.trim_end_matches('.').to_string())
        .filter(|s| !s.is_empty());

    let tailscale_ip = status_val["Self"]["TailscaleIPs"]
        .as_array()
        .and_then(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .find(|ip| ip.contains('.'))
                .map(ToString::to_string)
        });

    let https_certs_enabled = status_val["CertDomains"]
        .as_array()
        .map(|a| !a.is_empty())
        .unwrap_or(false);

    let health_warnings = status_val["Health"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let serve_val = run_tailscale_json(&["serve", "status", "--json"])
        .await
        .ok();
    let serve_active = serve_val
        .as_ref()
        .map(|v| {
            let serialized = v.to_string();
            serialized.contains(&format!(":{port}"))
                || serialized.contains(&format!("127.0.0.1:{port}"))
        })
        .unwrap_or(false);

    let recommended_url = dns_name.as_ref().map(|host| {
        if https_certs_enabled {
            format!("https://{host}")
        } else {
            format!("http://{host}:{port}")
        }
    });

    TailscaleDiagnostics {
        installed: true,
        running,
        backend_state,
        dns_name,
        tailscale_ip,
        https_certs_enabled,
        serve_active,
        recommended_url,
        admin_dns_url,
        health_warnings,
    }
}

/// Builds a complete remote access diagnostic snapshot for the running Hub node.
pub async fn collect_remote_access_status(state: &AppState) -> RemoteAccessStatus {
    let bind_addr = state.config.bind_addr.clone();
    let port = parse_port(&bind_addr);
    let is_lan_exposed = bind_addr.starts_with("0.0.0.0:") || !bind_addr.starts_with("127.0.0.1:");
    let localhost_url = format!("http://127.0.0.1:{port}");
    let lan_url = detect_lan_ipv4().map(|ip| format!("http://{ip}:{port}"));

    let saved = load_settings(&state.data_dir);
    let canonical_url = saved
        .as_ref()
        .and_then(|s| s.public_url.clone())
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| state.resolve_canonical_hub_url());

    let tailscale = probe_tailscale(port).await;
    let relay_cfg = state
        .relay_config
        .read()
        .map(|g| (g.enabled, g.relay_url.clone()))
        .unwrap_or((false, None));

    let preferred_mode = saved
        .as_ref()
        .and_then(|s| s.preferred_mode.clone())
        .unwrap_or_else(|| {
            if canonical_url.contains(".ts.net") || tailscale.serve_active {
                "tailscale".to_string()
            } else if canonical_url.starts_with("https://") {
                "proxy".to_string()
            } else {
                "lan".to_string()
            }
        });

    let recommended_client_url = if canonical_url.starts_with("https://")
        || (!canonical_url.contains("127.0.0.1") && !canonical_url.contains("localhost"))
    {
        canonical_url.clone()
    } else if tailscale.serve_active && tailscale.https_certs_enabled {
        tailscale
            .dns_name
            .as_ref()
            .map(|h| format!("https://{h}"))
            .unwrap_or_else(|| canonical_url.clone())
    } else if let Some(ref lan) = lan_url {
        lan.clone()
    } else {
        canonical_url.clone()
    };

    let mut setup_steps = Vec::new();
    if !is_lan_exposed {
        setup_steps.push(format!(
            "Start umh-host with `--bind 0.0.0.0:{port}` so phones, tablets, and TVs on your Wi-Fi or Tailscale can reach the Hub."
        ));
    }
    if tailscale.installed && tailscale.running {
        if !tailscale.https_certs_enabled {
            setup_steps.push(
                "Enable MagicDNS + HTTPS Certificates in Tailscale Admin Console (`https://login.tailscale.com/admin/dns`) so your constant `https://*.ts.net` domain works without ports."
                    .to_string(),
            );
        }
        if !tailscale.serve_active {
            setup_steps.push(format!(
                "Click 'Enable Tailscale HTTPS' or run `tailscale serve --bg {port}` on this PC after enabling HTTPS Certificates (`{}`).",
                tailscale.admin_dns_url
            ));
        }
    } else if !canonical_url.starts_with("https://") {
        setup_steps.push(
            "Install Tailscale (recommended private zero-config option) or attach a Cloudflare Tunnel (`cloudflared`) to give every device one constant HTTPS domain."
                .to_string(),
        );
    }

    let mut allowed_web_origins = state
        .allowed_web_origins
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    if let Ok(env_raw) = std::env::var("UMH_ALLOWED_WEB_ORIGINS") {
        for origin in parse_env_origins_str(&env_raw) {
            if !allowed_web_origins
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&origin))
            {
                allowed_web_origins.push(origin);
            }
        }
    }

    RemoteAccessStatus {
        canonical_url,
        preferred_mode,
        bind_addr,
        is_lan_exposed,
        lan_url,
        localhost_url,
        tailscale,
        relay_enabled: relay_cfg.0,
        relay_url: relay_cfg.1,
        recommended_client_url,
        allowed_web_origins,
        setup_steps,
    }
}

/// Returns live host LAN, Tailscale, and canonical domain diagnostics (`GET /api/v1/system/remote-access`).
pub async fn get_remote_access_status(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Json<RemoteAccessStatus> {
    Json(collect_remote_access_status(&state).await)
}

/// Updates and persists the canonical Hub domain URL (`PUT /api/v1/admin/remote-access`).
pub async fn update_remote_access(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Json(req): Json<UpdateRemoteAccessRequest>,
) -> Result<Json<RemoteAccessStatus>, ApiErrorResponse> {
    let normalized = normalize_hub_url(&req.public_url)?;
    let now = now_epoch_secs();
    let mut existing = load_settings(&state.data_dir).unwrap_or_default();
    let updated_origins = if let Some(origins) = req.allowed_web_origins {
        let mut validated = Vec::with_capacity(origins.len());
        for raw_origin in origins {
            let trimmed = raw_origin.trim();
            if trimmed.is_empty() {
                continue;
            }
            let normalized_origin = normalize_exact_origin(trimmed).ok_or_else(|| {
                ApiErrorResponse::bad_request(format!(
                    "Invalid or wildcard CORS origin '{trimmed}'. Specify an exact http:// or https:// origin (for example https://umh-dayatin.pages.dev)."
                ))
            })?;
            if !validated.contains(&normalized_origin) {
                validated.push(normalized_origin);
            }
        }
        validated
    } else {
        existing.allowed_web_origins
    };
    existing.public_url = Some(normalized.clone());
    existing.preferred_mode = req.preferred_mode.clone().or(existing.preferred_mode);
    existing.allowed_web_origins = updated_origins.clone();
    existing.updated_at_epoch_secs = now;

    save_settings(&state.data_dir, &existing)?;
    if let Ok(mut guard) = state.federation_advertise_url.write() {
        *guard = normalized.clone();
    }
    if let Ok(mut guard) = state.allowed_web_origins.write() {
        let mut next_origins = Vec::new();
        for base in &state.config.cors_allowed_origins {
            if let Some(exact) = normalize_exact_origin(base) {
                if !next_origins.contains(&exact) {
                    next_origins.push(exact);
                }
            }
        }
        for o in updated_origins {
            if !next_origins.contains(&o) {
                next_origins.push(o);
            }
        }
        *guard = next_origins;
    }

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::StorageRootModified,
        "urn:umh:system:remote-access",
        AuditOutcome::Success,
        &format!("{{\"public_url\":\"{normalized}\"}}"),
    )
    .await;

    Ok(Json(collect_remote_access_status(&state).await))
}

async fn execute_tailscale_serve(
    state: &AppState,
    port: u16,
) -> (bool, String, String, TailscaleDiagnostics) {
    let port_str = port.to_string();
    let cmd_preview = format!("tailscale serve --bg {port}");

    let fut = tokio::process::Command::new("tailscale")
        .args(["serve", "--bg", &port_str])
        .stdin(std::process::Stdio::null())
        .output();

    let (applied, message) = match tokio::time::timeout(Duration::from_secs(5), fut).await {
        Ok(Ok(out)) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let tail = probe_tailscale(port).await;
            if let Some(dns) = tail.dns_name.clone() {
                if tail.https_certs_enabled {
                    let https_url = format!("https://{dns}");
                    let mut existing = load_settings(&state.data_dir).unwrap_or_default();
                    existing.public_url = Some(https_url.clone());
                    existing.preferred_mode = Some("tailscale".to_string());
                    existing.updated_at_epoch_secs = now_epoch_secs();
                    let _ = save_settings(&state.data_dir, &existing);
                    if let Ok(mut guard) = state.federation_advertise_url.write() {
                        *guard = https_url;
                    }
                }
            }
            (
                true,
                if stdout.is_empty() {
                    format!("Tailscale HTTPS proxy enabled for port {port}.")
                } else {
                    stdout
                },
            )
        }
        Ok(Ok(out)) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let out_s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let combined = [err, out_s]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" | ");
            (
                false,
                if combined.is_empty() {
                    format!("Run `{cmd_preview}` in an Administrator terminal after enabling HTTPS Certificates in Tailscale Admin.")
                } else {
                    combined
                },
            )
        }
        Ok(Err(e)) => (
            false,
            format!("Tailscale CLI could not be launched ({e}). Install Tailscale and run `{cmd_preview}`."),
        ),
        Err(_) => (
            false,
            format!("Timed out waiting for Tailscale. Approve Serve & HTTPS Certificates in Tailscale Admin, then run `{cmd_preview}`."),
        ),
    };

    let tail = probe_tailscale(port).await;
    (applied, cmd_preview, message, tail)
}

/// Automatically enables `tailscale serve --bg <port>` on host boot when Tailscale is running
/// with HTTPS Certificates already enabled (opt out via `UMH_AUTO_TAILSCALE=0`).
pub async fn auto_configure_tailscale_on_boot(state: &AppState) {
    let auto_enabled = std::env::var("UMH_AUTO_TAILSCALE")
        .map(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "no"))
        .unwrap_or(true);
    if !auto_enabled {
        return;
    }

    let port = parse_port(&state.config.bind_addr);
    let tail = probe_tailscale(port).await;
    if !tail.installed || !tail.running {
        return;
    }

    if tail.https_certs_enabled && !tail.serve_active {
        let (applied, _cmd, msg, refreshed) = execute_tailscale_serve(state, port).await;
        if applied {
            tracing::info!(
                url = ?refreshed.recommended_url,
                "Auto-configured Tailscale HTTPS proxy on boot: {}",
                msg
            );
        } else {
            tracing::warn!("Tailscale boot auto-serve skipped: {}", msg);
        }
    } else if !tail.https_certs_enabled || !tail.serve_active {
        tracing::info!(
            dns_name = ?tail.dns_name,
            https_certs = tail.https_certs_enabled,
            serve_active = tail.serve_active,
            serve_approval_url = %tail.admin_dns_url,
            "Tailscale detected on host; enable HTTPS Certs (https://login.tailscale.com/admin/dns) & Serve ({}) for zero-config HTTPS domain",
            tail.admin_dns_url
        );
    }
}

/// Attempts to configure `tailscale serve --bg <port>` automatically (`POST /api/v1/admin/remote-access/apply-tailscale`).
pub async fn apply_tailscale_serve(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
) -> Result<Json<ApplyTailscaleResponse>, ApiErrorResponse> {
    let port = parse_port(&state.config.bind_addr);
    let (applied, cmd_preview, message, _) = execute_tailscale_serve(&state, port).await;
    if applied {
        record_admin_audit_persisted(
            &state,
            &super_admin.0,
            AuditEventType::StorageRootModified,
            "urn:umh:system:tailscale-serve",
            AuditOutcome::Success,
            &format!("{{\"command\":\"{cmd_preview}\"}}"),
        )
        .await;
    }

    let status = collect_remote_access_status(&state).await;
    Ok(Json(ApplyTailscaleResponse {
        applied,
        command: cmd_preview,
        message,
        status,
    }))
}

/// Public/Admin system diagnostics sub-router mounted at `/api/v1`.
pub fn router() -> Router<AppState> {
    Router::new().route("/system/remote-access", get(get_remote_access_status))
}

/// SuperAdmin remote access configuration sub-router mounted at `/api/v1/admin`.
pub fn admin_router() -> Router<AppState> {
    Router::new()
        .route("/remote-access", put(update_remote_access))
        .route(
            "/remote-access/apply-tailscale",
            post(apply_tailscale_serve),
        )
}
