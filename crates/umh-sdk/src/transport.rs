//! Lightweight async HTTP 1.1 transport layer for UMH SDK (direct TCP and E2E Blind Relay tunnels).

#![forbid(unsafe_code)]

use crate::error::{Result, SdkError};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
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

async fn read_until_bytes<S: AsyncRead + Unpin>(
    stream: &mut S,
    buf: &mut Vec<u8>,
    target_len: usize,
) -> Result<()> {
    let mut tmp = [0u8; 8192];
    while buf.len() < target_len {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Err(SdkError::Http {
                status: 500,
                message: "Unexpected EOF while reading HTTP body".to_string(),
            });
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    Ok(())
}

async fn read_chunked_body<S: AsyncRead + Unpin>(
    stream: &mut S,
    buf: &mut Vec<u8>,
) -> Result<Vec<u8>> {
    let mut decoded = Vec::new();
    let mut cursor = 0usize;

    loop {
        loop {
            if let Some(rel) = buf[cursor..].windows(2).position(|w| w == b"\r\n") {
                let size_line = String::from_utf8_lossy(&buf[cursor..cursor + rel]);
                let hex_part = size_line.split(';').next().unwrap_or("").trim();
                let chunk_len =
                    usize::from_str_radix(hex_part, 16).map_err(|_| SdkError::Http {
                        status: 500,
                        message: format!("Malformed chunked encoding length '{hex_part}'"),
                    })?;
                cursor += rel + 2;
                if chunk_len == 0 {
                    // Consume trailing CRLF after last chunk
                    read_until_bytes(stream, buf, cursor + 2).await.ok();
                    return Ok(decoded);
                }
                read_until_bytes(stream, buf, cursor + chunk_len + 2).await?;
                decoded.extend_from_slice(&buf[cursor..cursor + chunk_len]);
                cursor += chunk_len + 2;
                break;
            }
            let mut tmp = [0u8; 4096];
            let n = stream.read(&mut tmp).await?;
            if n == 0 {
                return Err(SdkError::Http {
                    status: 500,
                    message: "Unexpected EOF in chunked HTTP body".to_string(),
                });
            }
            buf.extend_from_slice(&tmp[..n]);
        }
    }
}

/// Sends a single HTTP/1.1 request over an existing async duplex stream (TCP or `EncryptedTunnelStream`).
pub async fn send_http_over_stream<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    host_header: &str,
    method: &str,
    uri: &str,
    body: Option<&[u8]>,
    token: Option<&str>,
    keep_alive: bool,
) -> Result<HttpResponse> {
    let body_bytes = body.unwrap_or_default();
    let body_len = body_bytes.len();
    let conn_hdr = if keep_alive { "keep-alive" } else { "close" };

    let mut req_str = format!(
        "{method} {uri} HTTP/1.1\r\n\
         Host: {host_header}\r\n\
         User-Agent: umh-rust-sdk/0.1.0\r\n\
         Connection: {conn_hdr}\r\n"
    );

    if let Some(t) = token {
        req_str.push_str(&format!("Authorization: Bearer {t}\r\n"));
    }

    if body_len > 0 || matches!(method, "POST" | "PUT" | "PATCH") {
        req_str.push_str("Content-Type: application/json\r\n");
        req_str.push_str(&format!("Content-Length: {body_len}\r\n"));
    }

    req_str.push_str("\r\n");

    stream.write_all(req_str.as_bytes()).await?;
    if body_len > 0 {
        stream.write_all(body_bytes).await?;
    }
    stream.flush().await?;

    let mut raw = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Err(SdkError::Http {
                status: 500,
                message: "Malformed HTTP response: EOF before header terminator".to_string(),
            });
        }
        raw.extend_from_slice(&tmp[..n]);
    };

    let header_str = String::from_utf8_lossy(&raw[..header_end]).to_string();
    let mut lines = header_str.lines();
    let status_line = lines.next().unwrap_or("");
    let mut parts = status_line.split_whitespace();
    let _proto = parts.next();
    let status: u16 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(500);

    let mut content_length: Option<usize> = None;
    let mut is_chunked = false;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key_lower = k.trim().to_ascii_lowercase();
            let val_trimmed = v.trim();
            if key_lower == "content-length" {
                content_length = val_trimmed.parse::<usize>().ok();
            } else if key_lower == "transfer-encoding"
                && val_trimmed.to_ascii_lowercase().contains("chunked")
            {
                is_chunked = true;
            }
        }
    }

    let mut body_buf = raw[header_end + 4..].to_vec();
    let body_data = if is_chunked {
        read_chunked_body(stream, &mut body_buf).await?
    } else if let Some(len) = content_length {
        read_until_bytes(stream, &mut body_buf, len).await?;
        body_buf.truncate(len);
        body_buf
    } else {
        stream.read_to_end(&mut body_buf).await?;
        body_buf
    };

    Ok(HttpResponse {
        status,
        body: body_data,
    })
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
        let host_hdr = format!("{host}:{port}");
        send_http_over_stream(&mut stream, &host_hdr, method, uri, body, token, false).await
    };

    tokio::time::timeout(timeout, fut)
        .await
        .map_err(|_| SdkError::Timeout(timeout))?
}
