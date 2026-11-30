//! High-Performance Cross-Platform Async Socket Transport.
//!
//! Provides the `AsyncTransport` trait along with:
//! - `TcpTransport`: Tokio-based low-latency TCP transport with disabled Nagle's algorithm.
//! - `MemoryTransport`: In-memory bidirectional transport using `tokio::io::duplex` for deterministic unit and integration testing.

use crate::error::{NetworkError, Result};
use crate::framing::{Frame, HEADER_LEN};
use crate::state::{ConnectionState, ConnectionTracker};
use bytes::BytesMut;
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::net::TcpStream;

/// Default buffer read capacity (64 KB).
pub const DEFAULT_READ_BUF_CAPACITY: usize = 64 * 1024;

/// Core asynchronous transport trait for UMH packet streams.
#[async_trait::async_trait]
pub trait AsyncTransport: Send + Sync {
    /// Sends a single framed packet across the underlying transport.
    async fn send_frame(&mut self, frame: &Frame) -> Result<()>;

    /// Receives the next frame from the transport.
    ///
    /// Returns:
    /// - `Ok(Some(frame))` on successful reception.
    /// - `Ok(None)` if the transport was cleanly closed by the remote peer (EOF).
    /// - `Err(...)` if a transport or protocol error occurred.
    async fn recv_frame(&mut self) -> Result<Option<Frame>>;

    /// Gracefully flushes and terminates the connection.
    async fn close(&mut self) -> Result<()>;

    /// Current local socket address, if applicable.
    fn local_addr(&self) -> Option<SocketAddr>;

    /// Current peer socket address, if applicable.
    fn peer_addr(&self) -> Option<SocketAddr>;

    /// Returns a reference to the connection state tracker.
    fn tracker(&self) -> &ConnectionTracker;

    /// Returns a mutable reference to the connection state tracker.
    fn tracker_mut(&mut self) -> &mut ConnectionTracker;
}

/// TCP transport implementation backed by Tokio's `TcpStream`.
pub struct TcpTransport {
    stream: TcpStream,
    read_buf: BytesMut,
    tracker: ConnectionTracker,
    local_addr: Option<SocketAddr>,
    peer_addr: Option<SocketAddr>,
}

impl TcpTransport {
    /// Connects to a remote socket address and configures low-latency socket parameters.
    pub async fn connect(addr: SocketAddr) -> Result<Self> {
        let mut tracker = ConnectionTracker::new();
        tracker.transition_to(ConnectionState::Connecting)?;

        let stream = TcpStream::connect(addr).await?;
        stream.set_nodelay(true)?;

        let local_addr = stream.local_addr().ok();
        let peer_addr = stream.peer_addr().ok();

        tracker.transition_to(ConnectionState::Established)?;

        Ok(Self {
            stream,
            read_buf: BytesMut::with_capacity(DEFAULT_READ_BUF_CAPACITY),
            tracker,
            local_addr,
            peer_addr,
        })
    }

    /// Wraps an existing accepted `TcpStream`.
    pub fn from_stream(stream: TcpStream) -> Result<Self> {
        stream.set_nodelay(true)?;
        let local_addr = stream.local_addr().ok();
        let peer_addr = stream.peer_addr().ok();

        Ok(Self {
            stream,
            read_buf: BytesMut::with_capacity(DEFAULT_READ_BUF_CAPACITY),
            tracker: ConnectionTracker::established(),
            local_addr,
            peer_addr,
        })
    }
}

#[async_trait::async_trait]
impl AsyncTransport for TcpTransport {
    async fn send_frame(&mut self, frame: &Frame) -> Result<()> {
        let bytes = frame.to_bytes();
        self.stream.write_all(&bytes).await?;
        self.stream.flush().await?;
        self.tracker.record_sent(bytes.len());
        Ok(())
    }

    async fn recv_frame(&mut self) -> Result<Option<Frame>> {
        loop {
            // First attempt to decode any full frames already buffered
            if let Some(frame) = Frame::decode(&mut self.read_buf)? {
                self.tracker
                    .record_received(HEADER_LEN + frame.payload.len());
                return Ok(Some(frame));
            }

            // Await more bytes from TCP stream
            let n = self.stream.read_buf(&mut self.read_buf).await?;
            if n == 0 {
                // EOF reached
                if self.read_buf.is_empty() {
                    let _ = self.tracker.transition_to(ConnectionState::Closed);
                    return Ok(None);
                } else {
                    let _ = self.tracker.transition_to(ConnectionState::Failed);
                    return Err(NetworkError::Framing(
                        "Unexpected EOF with partial frame remaining in buffer".into(),
                    ));
                }
            }
        }
    }

    async fn close(&mut self) -> Result<()> {
        let _ = self.tracker.transition_to(ConnectionState::Closing);
        self.stream.shutdown().await?;
        let _ = self.tracker.transition_to(ConnectionState::Closed);
        Ok(())
    }

    fn local_addr(&self) -> Option<SocketAddr> {
        self.local_addr
    }

    fn peer_addr(&self) -> Option<SocketAddr> {
        self.peer_addr
    }

    fn tracker(&self) -> &ConnectionTracker {
        &self.tracker
    }

    fn tracker_mut(&mut self) -> &mut ConnectionTracker {
        &mut self.tracker
    }
}

/// In-memory bidirectional transport using Tokio `DuplexStream`.
pub struct MemoryTransport {
    stream: DuplexStream,
    read_buf: BytesMut,
    tracker: ConnectionTracker,
}

impl MemoryTransport {
    /// Creates a connected pair of in-memory transports for testing.
    pub fn pair(max_buf_size: usize) -> (Self, Self) {
        let (a, b) = tokio::io::duplex(max_buf_size);

        (
            Self {
                stream: a,
                read_buf: BytesMut::with_capacity(DEFAULT_READ_BUF_CAPACITY),
                tracker: ConnectionTracker::established(),
            },
            Self {
                stream: b,
                read_buf: BytesMut::with_capacity(DEFAULT_READ_BUF_CAPACITY),
                tracker: ConnectionTracker::established(),
            },
        )
    }
}

#[async_trait::async_trait]
impl AsyncTransport for MemoryTransport {
    async fn send_frame(&mut self, frame: &Frame) -> Result<()> {
        let bytes = frame.to_bytes();
        self.stream.write_all(&bytes).await?;
        self.stream.flush().await?;
        self.tracker.record_sent(bytes.len());
        Ok(())
    }

    async fn recv_frame(&mut self) -> Result<Option<Frame>> {
        loop {
            if let Some(frame) = Frame::decode(&mut self.read_buf)? {
                self.tracker
                    .record_received(HEADER_LEN + frame.payload.len());
                return Ok(Some(frame));
            }

            let n = self.stream.read_buf(&mut self.read_buf).await?;
            if n == 0 {
                if self.read_buf.is_empty() {
                    let _ = self.tracker.transition_to(ConnectionState::Closed);
                    return Ok(None);
                } else {
                    let _ = self.tracker.transition_to(ConnectionState::Failed);
                    return Err(NetworkError::Framing(
                        "Unexpected EOF with partial frame remaining in buffer".into(),
                    ));
                }
            }
        }
    }

    async fn close(&mut self) -> Result<()> {
        let _ = self.tracker.transition_to(ConnectionState::Closing);
        self.stream.shutdown().await?;
        let _ = self.tracker.transition_to(ConnectionState::Closed);
        Ok(())
    }

    fn local_addr(&self) -> Option<SocketAddr> {
        None
    }

    fn peer_addr(&self) -> Option<SocketAddr> {
        None
    }

    fn tracker(&self) -> &ConnectionTracker {
        &self.tracker
    }

    fn tracker_mut(&mut self) -> &mut ConnectionTracker {
        &mut self.tracker
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::MessageType;
    use bytes::Bytes;

    #[tokio::test]
    async fn test_memory_transport_exchange() {
        let (mut client, mut server) = MemoryTransport::pair(1024 * 1024);

        let ping_frame = Frame::ping(42);
        client.send_frame(&ping_frame).await.unwrap();

        let received = server.recv_frame().await.unwrap().expect("frame expected");
        assert_eq!(received.header.msg_type, MessageType::Ping);
        assert_eq!(received.header.sequence, 42);

        let pong_frame = Frame::pong(42);
        server.send_frame(&pong_frame).await.unwrap();

        let reply = client.recv_frame().await.unwrap().expect("frame expected");
        assert_eq!(reply.header.msg_type, MessageType::Pong);
        assert_eq!(reply.header.sequence, 42);

        assert_eq!(client.tracker().frames_sent(), 1);
        assert_eq!(client.tracker().frames_received(), 1);
        assert_eq!(server.tracker().frames_sent(), 1);
        assert_eq!(server.tracker().frames_received(), 1);
    }

    #[tokio::test]
    async fn test_memory_transport_graceful_close() {
        let (mut client, mut server) = MemoryTransport::pair(1024 * 1024);

        let close_frame = Frame::close(0, 1);
        client.send_frame(&close_frame).await.unwrap();
        client.close().await.unwrap();

        let received = server.recv_frame().await.unwrap().expect("close frame");
        assert_eq!(received.header.msg_type, MessageType::Close);

        let eof = server.recv_frame().await.unwrap();
        assert!(eof.is_none());
        assert_eq!(server.tracker().state(), ConnectionState::Closed);
    }

    #[tokio::test]
    async fn test_memory_transport_data_stream() {
        let (mut sender, mut receiver) = MemoryTransport::pair(1024 * 1024);
        let payload = Bytes::from(vec![0x42; 65536]);

        let frame = Frame::data(1, 100, payload.clone()).unwrap();
        sender.send_frame(&frame).await.unwrap();

        let received = receiver.recv_frame().await.unwrap().expect("data frame");
        assert_eq!(received.header.stream_id, 1);
        assert_eq!(received.header.sequence, 100);
        assert_eq!(received.payload, payload);
    }
}
