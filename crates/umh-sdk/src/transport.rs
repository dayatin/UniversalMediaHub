//! Lightweight, zero-external-dependency async HTTP 1.1 transport layer for UMH SDK.

#![forbid(unsafe_code)]

use crate::error::{Result, SdkError};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Raw HTTP response container.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    /// HTTP response status code (e.g. 200, 401, 404).
    pub status: u16,
    /// Raw response body bytes.
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Deserializes JSON response body into target type.
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        if self.status >= 400 {
            let msg = String::from_utf8_lossy(&self.body).to_string();
            return Err(SdkError::Http {
                status: self.status,
                message: msg,
            });
        }
        serde_json::from_slice(&self.body).map_err(SdkError::Serialization)
    }

    /// Returns response body as UTF-8 string.
    pub fn text(&self) -> Result<String> {
        if self.status >= 400 {
            let msg = String::from_utf8_lossy(&self.body).to_string();
            return Err(SdkError::Http {
                status: self.status,
                message: msg,
            });
        }
        Ok(String::from_utf8_lossy(&self.body).to_string())
    }
}

/// Parses a server URL string into `(host, port, path_prefix)`.
pub fn parse_url(url: &str) -> Result<(String, u16, String)> {
    let clean = url.trim().trim_start_matches("http://");
    let (host_port, path_prefix) = if let Some(idx) = clean.find('/') {
        (&clean[..idx], &clean[idx..])
    } else {
        (clean, "")
    };

    let (host, port) = if let Some(idx) = host_port.rfind(':') {
        let host = &host_port[..idx];
        let port_str = &host_port[idx + 1..];
        let port: u16 = port_str
            .parse()
            .map_err(|_| SdkError::InvalidUrl(url.to_string()))?;
        (host.to_string(), port)
    } else {
        (host_port.to_string(), 80)
    };

    Ok((host, port, path_prefix.to_string()))
}

/// Sends an async HTTP 1.1 request to the specified target.
pub async fn send_http_request(
    host: &str,
    port: u16,
    method: &str,
    uri: &str,
    body: Option<&[u8]>,
    token: Option<&str>,
    timeout: Duration,
) -> Result<HttpResponse> {
    let fut = async {
        let addr = format!("{host}:{port}");
        let mut stream = TcpStream::connect(&addr).await?;

        let body_bytes = body.unwrap_or_default();
        let body_len = body_bytes.len();

        let mut req_str = format!(
            "{method} {uri} HTTP/1.1\r\n\
             Host: {host}:{port}\r\n\
             User-Agent: umh-rust-sdk/0.1.0\r\n\
             Connection: close\r\n"
        );

        if let Some(t) = token {
            req_str.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }

        if body_len > 0 {
            req_str.push_str("Content-Type: application/json\r\n");
            req_str.push_str(&format!("Content-Length: {body_len}\r\n"));
        }

        req_str.push_str("\r\n");

        stream.write_all(req_str.as_bytes()).await?;
        if body_len > 0 {
            stream.write_all(body_bytes).await?;
        }
        stream.flush().await?;

        // Read complete response
        let mut resp_bytes = Vec::new();
        stream.read_to_end(&mut resp_bytes).await?;

        // Parse status line and separate headers from body
        let header_end = resp_bytes
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| SdkError::Http {
                status: 500,
                message: "Malformed HTTP response: missing header terminator".to_string(),
            })?;

        let header_str = String::from_utf8_lossy(&resp_bytes[..header_end]);
        let mut lines = header_str.lines();
        let status_line = lines.next().unwrap_or("");
        let mut parts = status_line.split_whitespace();
        let _proto = parts.next();
        let status: u16 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(500);

        let body_data = resp_bytes[header_end + 4..].to_vec();

        Ok(HttpResponse {
            status,
            body: body_data,
        })
    };

    tokio::time::timeout(timeout, fut)
        .await
        .map_err(|_| SdkError::Timeout(timeout))?
}
