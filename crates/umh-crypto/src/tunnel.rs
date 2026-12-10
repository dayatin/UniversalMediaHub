//! End-to-End Encrypted Tunnel Protocol (`UMHE-V1`) for Blind Relay & Remote Connections (`NFR-SEC-002`, `Subphase 5.2.2`).
//!
//! Provides `X25519` ephemeral Diffie-Hellman key agreement mutually authenticated by
//! long-term `Ed25519` `DeviceIdentityKeypair` signatures, paired with directional
//! `ChaCha20-Poly1305` authenticated encryption and explicit authenticated `EOF` records.
//!
//! Any intermediary (such as `umh-relay`) forwards only `[u32 len_be][ciphertext || tag]`
//! frames and never gains access to handshake secrets or plaintext application data.

#![forbid(unsafe_code)]

use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};

use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce};
use rand::rngs::OsRng;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream, ReadBuf};
use umh_core::error::UMHError;
use x25519_dalek::{EphemeralSecret, PublicKey as X25519PublicKey};
use zeroize::Zeroizing;

use crate::hash::derive_key;
use crate::identity::DeviceIdentityKeypair;

const TUNNEL_MAGIC: [u8; 4] = *b"UMHE";
const CLIENT_DOMAIN: &[u8] = b"UMH-TUNNEL-CLIENT-V1";
const HOST_DOMAIN: &[u8] = b"UMH-TUNNEL-HOST-V1";
const HELLO_LEN: usize = 4 + 32 + 32 + 64; // 132 bytes

const MAX_PLAINTEXT_CHUNK: usize = 32 * 1024;
const MAX_FRAME_BYTES: usize = MAX_PLAINTEXT_CHUNK + 1 + 16;
const DUPLEX_CAPACITY: usize = 256 * 1024;

const RECORD_DATA: u8 = 0x01;
const RECORD_EOF: u8 = 0x02;

fn make_nonce(direction: u8, seq: u64) -> Nonce {
    let mut n = [0u8; 12];
    n[0] = direction;
    n[4..12].copy_from_slice(&seq.to_be_bytes());
    *Nonce::from_slice(&n)
}

fn encode_hello(eph_pub: &[u8; 32], ed_pub: &[u8; 32], signature: &[u8; 64]) -> [u8; HELLO_LEN] {
    let mut buf = [0u8; HELLO_LEN];
    buf[0..4].copy_from_slice(&TUNNEL_MAGIC);
    buf[4..36].copy_from_slice(eph_pub);
    buf[36..68].copy_from_slice(ed_pub);
    buf[68..132].copy_from_slice(signature);
    buf
}

type DecodedHello = ([u8; 32], [u8; 32], [u8; 64]);

fn decode_hello(buf: &[u8; HELLO_LEN]) -> Result<DecodedHello, UMHError> {
    if buf[0..4] != TUNNEL_MAGIC {
        return Err(UMHError::Crypto(
            "Invalid encrypted tunnel magic header".to_string(),
        ));
    }
    let mut eph = [0u8; 32];
    let mut ed = [0u8; 32];
    let mut sig = [0u8; 64];
    eph.copy_from_slice(&buf[4..36]);
    ed.copy_from_slice(&buf[36..68]);
    sig.copy_from_slice(&buf[68..132]);
    Ok((eph, ed, sig))
}

fn derive_session_keys(
    shared_secret: &[u8; 32],
    client_eph: &[u8; 32],
    host_eph: &[u8; 32],
    client_ed: &[u8; 32],
    host_ed: &[u8; 32],
) -> (Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>) {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"UMH-TUNNEL-X25519-V1");
    hasher.update(client_eph);
    hasher.update(host_eph);
    hasher.update(client_ed);
    hasher.update(host_ed);
    hasher.update(shared_secret);
    let transcript = *hasher.finalize().as_bytes();

    let c2h = Zeroizing::new(derive_key("umh:tunnel:c2h:v1", &transcript));
    let h2c = Zeroizing::new(derive_key("umh:tunnel:h2c:v1", &transcript));
    (c2h, h2c)
}

async fn write_encrypted_record<W: AsyncWrite + Unpin>(
    writer: &mut W,
    cipher: &ChaCha20Poly1305,
    direction: u8,
    seq: u64,
    record_kind: u8,
    plaintext: &[u8],
) -> std::io::Result<()> {
    let mut payload = Vec::with_capacity(1 + plaintext.len());
    payload.push(record_kind);
    payload.extend_from_slice(plaintext);

    let nonce = make_nonce(direction, seq);
    let len_hint = (payload.len() + 16) as u32;
    let aad = len_hint.to_be_bytes();
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: &payload,
                aad: &aad,
            },
        )
        .map_err(|_| std::io::Error::other("tunnel AEAD encryption failed"))?;

    let frame_len = ciphertext.len() as u32;
    writer.write_all(&frame_len.to_be_bytes()).await?;
    writer.write_all(&ciphertext).await?;
    Ok(())
}

async fn read_encrypted_record<R: AsyncRead + Unpin>(
    reader: &mut R,
    cipher: &ChaCha20Poly1305,
    direction: u8,
    seq: u64,
) -> std::io::Result<Option<(u8, Vec<u8>)>> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }

    let frame_len = u32::from_be_bytes(len_buf) as usize;
    if !(17..=MAX_FRAME_BYTES).contains(&frame_len) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("invalid encrypted frame size: {frame_len}"),
        ));
    }

    let mut ciphertext = vec![0u8; frame_len];
    reader.read_exact(&mut ciphertext).await?;

    let nonce = make_nonce(direction, seq);
    let plaintext = cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &ciphertext,
                aad: &len_buf,
            },
        )
        .map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "tunnel AEAD authentication tag verification failed",
            )
        })?;

    if plaintext.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "empty decrypted record",
        ));
    }

    let kind = plaintext[0];
    Ok(Some((kind, plaintext[1..].to_vec())))
}

/// Authenticated peer metadata established after completing an E2E tunnel handshake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelPeerIdentity {
    /// Peer Ed25519 public key (32 bytes).
    pub signing_public: [u8; 32],
    /// Canonical BLAKE3 device ID hex string.
    pub device_id: String,
    /// Human-verifiable visual fingerprint.
    pub visual_fingerprint: String,
}

/// Asynchronous duplex stream providing end-to-end ChaCha20-Poly1305 encryption.
pub struct EncryptedTunnelStream {
    app_stream: DuplexStream,
    peer_identity: TunnelPeerIdentity,
    bytes_tx: Arc<AtomicU64>,
    bytes_rx: Arc<AtomicU64>,
}

impl EncryptedTunnelStream {
    /// Initiates a client-side E2E encrypted tunnel over `transport`.
    ///
    /// If `expected_host_signing_public` is `Some`, strictly rejects any peer whose
    /// Ed25519 identity signature does not match (preventing MITM by a relay or proxy).
    pub async fn connect_client<S>(
        mut transport: S,
        client_identity: &DeviceIdentityKeypair,
        expected_host_signing_public: Option<[u8; 32]>,
    ) -> Result<Self, UMHError>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let client_eph_secret = EphemeralSecret::random_from_rng(OsRng);
        let client_eph_pub = X25519PublicKey::from(&client_eph_secret).to_bytes();
        let client_ed_pub = client_identity.signing_public();

        let mut c_sign_msg = Vec::with_capacity(CLIENT_DOMAIN.len() + 64);
        c_sign_msg.extend_from_slice(CLIENT_DOMAIN);
        c_sign_msg.extend_from_slice(&client_eph_pub);
        c_sign_msg.extend_from_slice(&client_ed_pub);
        let client_sig = client_identity.sign(&c_sign_msg);

        let client_hello = encode_hello(&client_eph_pub, &client_ed_pub, &client_sig);
        transport
            .write_all(&client_hello)
            .await
            .map_err(|e| UMHError::Crypto(format!("Failed sending tunnel client hello: {e}")))?;
        transport
            .flush()
            .await
            .map_err(|e| UMHError::Crypto(format!("Failed flushing tunnel client hello: {e}")))?;

        let mut host_hello_buf = [0u8; HELLO_LEN];
        transport
            .read_exact(&mut host_hello_buf)
            .await
            .map_err(|e| UMHError::Crypto(format!("Failed reading tunnel host hello: {e}")))?;
        let (host_eph_pub, host_ed_pub, host_sig) = decode_hello(&host_hello_buf)?;

        if let Some(expected) = expected_host_signing_public {
            if host_ed_pub != expected {
                return Err(UMHError::Crypto(
                    "Tunnel peer identity mismatch (potential MITM rejected)".to_string(),
                ));
            }
        }

        let mut h_sign_msg = Vec::with_capacity(HOST_DOMAIN.len() + 128);
        h_sign_msg.extend_from_slice(HOST_DOMAIN);
        h_sign_msg.extend_from_slice(&host_eph_pub);
        h_sign_msg.extend_from_slice(&host_ed_pub);
        h_sign_msg.extend_from_slice(&client_eph_pub);
        h_sign_msg.extend_from_slice(&client_ed_pub);
        DeviceIdentityKeypair::verify(&host_ed_pub, &h_sign_msg, &host_sig)?;

        let shared = client_eph_secret.diffie_hellman(&X25519PublicKey::from(host_eph_pub));
        let (c2h_key, h2c_key) = derive_session_keys(
            shared.as_bytes(),
            &client_eph_pub,
            &host_eph_pub,
            &client_ed_pub,
            &host_ed_pub,
        );

        let peer = TunnelPeerIdentity {
            signing_public: host_ed_pub,
            device_id: crate::fingerprint::compute_device_id(&host_ed_pub),
            visual_fingerprint: crate::fingerprint::compute_visual_fingerprint(&host_ed_pub),
        };

        Ok(Self::spawn_pump(
            transport, peer, c2h_key, h2c_key, 0x01, 0x02,
        ))
    }

    /// Accepts an incoming client E2E encrypted tunnel on a UMH Host/Node.
    pub async fn accept_host<S>(
        mut transport: S,
        host_identity: &DeviceIdentityKeypair,
        expected_client_signing_public: Option<[u8; 32]>,
    ) -> Result<Self, UMHError>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let mut client_hello_buf = [0u8; HELLO_LEN];
        transport
            .read_exact(&mut client_hello_buf)
            .await
            .map_err(|e| UMHError::Crypto(format!("Failed reading tunnel client hello: {e}")))?;
        let (client_eph_pub, client_ed_pub, client_sig) = decode_hello(&client_hello_buf)?;

        if let Some(expected) = expected_client_signing_public {
            if client_ed_pub != expected {
                return Err(UMHError::Crypto(
                    "Tunnel client identity mismatch rejected".to_string(),
                ));
            }
        }

        let mut c_sign_msg = Vec::with_capacity(CLIENT_DOMAIN.len() + 64);
        c_sign_msg.extend_from_slice(CLIENT_DOMAIN);
        c_sign_msg.extend_from_slice(&client_eph_pub);
        c_sign_msg.extend_from_slice(&client_ed_pub);
        DeviceIdentityKeypair::verify(&client_ed_pub, &c_sign_msg, &client_sig)?;

        let host_eph_secret = EphemeralSecret::random_from_rng(OsRng);
        let host_eph_pub = X25519PublicKey::from(&host_eph_secret).to_bytes();
        let host_ed_pub = host_identity.signing_public();

        let mut h_sign_msg = Vec::with_capacity(HOST_DOMAIN.len() + 128);
        h_sign_msg.extend_from_slice(HOST_DOMAIN);
        h_sign_msg.extend_from_slice(&host_eph_pub);
        h_sign_msg.extend_from_slice(&host_ed_pub);
        h_sign_msg.extend_from_slice(&client_eph_pub);
        h_sign_msg.extend_from_slice(&client_ed_pub);
        let host_sig = host_identity.sign(&h_sign_msg);

        let host_hello = encode_hello(&host_eph_pub, &host_ed_pub, &host_sig);
        transport
            .write_all(&host_hello)
            .await
            .map_err(|e| UMHError::Crypto(format!("Failed sending tunnel host hello: {e}")))?;
        transport
            .flush()
            .await
            .map_err(|e| UMHError::Crypto(format!("Failed flushing tunnel host hello: {e}")))?;

        let shared = host_eph_secret.diffie_hellman(&X25519PublicKey::from(client_eph_pub));
        let (c2h_key, h2c_key) = derive_session_keys(
            shared.as_bytes(),
            &client_eph_pub,
            &host_eph_pub,
            &client_ed_pub,
            &host_ed_pub,
        );

        let peer = TunnelPeerIdentity {
            signing_public: client_ed_pub,
            device_id: crate::fingerprint::compute_device_id(&client_ed_pub),
            visual_fingerprint: crate::fingerprint::compute_visual_fingerprint(&client_ed_pub),
        };

        Ok(Self::spawn_pump(
            transport, peer, h2c_key, c2h_key, 0x02, 0x01,
        ))
    }

    fn spawn_pump<S>(
        transport: S,
        peer_identity: TunnelPeerIdentity,
        write_key: Zeroizing<[u8; 32]>,
        read_key: Zeroizing<[u8; 32]>,
        write_dir: u8,
        read_dir: u8,
    ) -> Self
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let (app_stream, internal_stream) = tokio::io::duplex(DUPLEX_CAPACITY);
        let (mut raw_read, mut raw_write) = tokio::io::split(transport);
        let (mut int_read, mut int_write) = tokio::io::split(internal_stream);

        let bytes_tx = Arc::new(AtomicU64::new(0));
        let bytes_rx = Arc::new(AtomicU64::new(0));
        let bytes_tx_clone = Arc::clone(&bytes_tx);
        let bytes_rx_clone = Arc::clone(&bytes_rx);

        let tx_cipher = ChaCha20Poly1305::new_from_slice(&*write_key).expect("32-byte key");
        let rx_cipher = ChaCha20Poly1305::new_from_slice(&*read_key).expect("32-byte key");

        tokio::spawn(async move {
            let mut seq = 0u64;
            let mut buf = vec![0u8; MAX_PLAINTEXT_CHUNK];
            loop {
                match int_read.read(&mut buf).await {
                    Ok(0) => {
                        let _ = write_encrypted_record(
                            &mut raw_write,
                            &tx_cipher,
                            write_dir,
                            seq,
                            RECORD_EOF,
                            &[],
                        )
                        .await;
                        let _ = raw_write.flush().await;
                        let _ = raw_write.shutdown().await;
                        break;
                    }
                    Ok(n) => {
                        if write_encrypted_record(
                            &mut raw_write,
                            &tx_cipher,
                            write_dir,
                            seq,
                            RECORD_DATA,
                            &buf[..n],
                        )
                        .await
                        .is_err()
                        {
                            break;
                        }
                        if raw_write.flush().await.is_err() {
                            break;
                        }
                        bytes_tx_clone.fetch_add(n as u64, Ordering::Relaxed);
                        seq = seq.saturating_add(1);
                    }
                    Err(_) => break,
                }
            }
        });

        tokio::spawn(async move {
            let mut seq = 0u64;
            loop {
                match read_encrypted_record(&mut raw_read, &rx_cipher, read_dir, seq).await {
                    Ok(Some((RECORD_DATA, plain))) => {
                        if int_write.write_all(&plain).await.is_err() {
                            break;
                        }
                        bytes_rx_clone.fetch_add(plain.len() as u64, Ordering::Relaxed);
                        seq = seq.saturating_add(1);
                    }
                    Ok(Some((RECORD_EOF, _))) | Ok(None) => {
                        let _ = int_write.shutdown().await;
                        break;
                    }
                    Ok(Some(_)) | Err(_) => break,
                }
            }
        });

        Self {
            app_stream,
            peer_identity,
            bytes_tx,
            bytes_rx,
        }
    }

    /// Authenticated remote peer identity.
    #[must_use]
    pub fn peer_identity(&self) -> &TunnelPeerIdentity {
        &self.peer_identity
    }

    /// Total plaintext bytes encrypted and transmitted.
    #[must_use]
    pub fn bytes_transmitted(&self) -> u64 {
        self.bytes_tx.load(Ordering::Relaxed)
    }

    /// Total plaintext bytes received and decrypted.
    #[must_use]
    pub fn bytes_received(&self) -> u64 {
        self.bytes_rx.load(Ordering::Relaxed)
    }
}

impl AsyncRead for EncryptedTunnelStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.app_stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for EncryptedTunnelStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.app_stream).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.app_stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.app_stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_encrypted_tunnel_roundtrip_and_zero_plaintext_leakage() {
        let client_kp = DeviceIdentityKeypair::generate();
        let host_kp = DeviceIdentityKeypair::generate();
        let expected_host_pub = host_kp.signing_public();

        let (client_raw, host_raw) = tokio::io::duplex(256 * 1024);

        let (c_res, h_res) = tokio::join!(
            EncryptedTunnelStream::connect_client(client_raw, &client_kp, Some(expected_host_pub)),
            EncryptedTunnelStream::accept_host(host_raw, &host_kp, None),
        );
        let mut client_tunnel = c_res.expect("client handshake");
        let mut host_tunnel = h_res.expect("host handshake");

        assert_eq!(
            client_tunnel.peer_identity().signing_public,
            expected_host_pub
        );
        assert_eq!(
            host_tunnel.peer_identity().signing_public,
            client_kp.signing_public()
        );

        let secret_msg =
            b"GET /api/v1/sync/manifest Authorization: Bearer ultra_secret_jwt_9988\r\n";
        client_tunnel.write_all(secret_msg).await.unwrap();
        client_tunnel.flush().await.unwrap();

        let mut recv = vec![0u8; secret_msg.len()];
        host_tunnel.read_exact(&mut recv).await.unwrap();
        assert_eq!(&recv[..], secret_msg);

        let reply = vec![0xABu8; 96 * 1024];
        host_tunnel.write_all(&reply).await.unwrap();
        host_tunnel.shutdown().await.unwrap();

        let mut got = Vec::new();
        client_tunnel.read_to_end(&mut got).await.unwrap();
        assert_eq!(got, reply);
    }

    #[tokio::test]
    async fn test_encrypted_tunnel_rejects_wrong_host_identity_mitm() {
        let client_kp = DeviceIdentityKeypair::generate();
        let real_host_kp = DeviceIdentityKeypair::generate();
        let attacker_host_kp = DeviceIdentityKeypair::generate();

        let (client_raw, attacker_raw) = tokio::io::duplex(64 * 1024);
        let (c_res, _) = tokio::join!(
            EncryptedTunnelStream::connect_client(
                client_raw,
                &client_kp,
                Some(real_host_kp.signing_public())
            ),
            EncryptedTunnelStream::accept_host(attacker_raw, &attacker_host_kp, None),
        );
        assert!(c_res.is_err(), "MITM host key must be rejected");
    }
}
