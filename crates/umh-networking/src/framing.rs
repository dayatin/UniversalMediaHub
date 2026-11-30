//! Binary Packet Framing Protocol (`UMHP` — Universal Media Hub Protocol).
//!
//! Implements a 36-byte high-performance fixed binary header, BLAKE3 checksum verification
//! for both header and payload, stream multiplexing IDs, sequence numbers, and
//! a 16 MB payload ceiling to prevent memory-exhaustion denial of service attacks.

use crate::error::{NetworkError, Result};
use bytes::{Buf, BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize};

/// Fixed 4-byte magic identifier for UMH protocol frames: `b"UMHP"`.
pub const MAGIC: [u8; 4] = *b"UMHP";

/// Current protocol wire version.
pub const CURRENT_VERSION: u16 = 1;

/// Fixed length of the binary frame header in bytes.
pub const HEADER_LEN: usize = 36;

/// Maximum payload size permitted per frame (16 MB DOS guard).
pub const MAX_PAYLOAD_LEN: usize = 16 * 1024 * 1024;

/// No flags set.
pub const FLAG_NONE: u16 = 0x0000;
/// Payload is compressed.
pub const FLAG_COMPRESSED: u16 = 0x0001;
/// Payload is end-to-end encrypted.
pub const FLAG_ENCRYPTED: u16 = 0x0002;
/// Urgent / high-priority control message.
pub const FLAG_URGENT: u16 = 0x0004;
/// Final frame for this stream (graceful termination).
pub const FLAG_FIN: u16 = 0x0008;

/// Protocol message type identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u16)]
pub enum MessageType {
    /// Initial connection handshake request.
    Handshake = 1,
    /// Connection handshake acknowledgment.
    HandshakeAck = 2,
    /// Keep-alive heartbeat ping.
    Ping = 3,
    /// Keep-alive heartbeat pong.
    Pong = 4,
    /// Relay admission ticket presentation.
    TicketAdmission = 5,
    /// Relay admission ticket acceptance.
    TicketAck = 6,
    /// Multiplexed data stream payload.
    DataStream = 7,
    /// Stream data acknowledgment / flow control.
    StreamAck = 8,
    /// Graceful stream or session termination.
    Close = 9,
    /// Explicit error notification.
    Error = 10,
}

impl MessageType {
    /// Converts a raw `u16` wire value to a `MessageType`.
    pub fn from_u16(val: u16) -> Result<Self> {
        match val {
            1 => Ok(Self::Handshake),
            2 => Ok(Self::HandshakeAck),
            3 => Ok(Self::Ping),
            4 => Ok(Self::Pong),
            5 => Ok(Self::TicketAdmission),
            6 => Ok(Self::TicketAck),
            7 => Ok(Self::DataStream),
            8 => Ok(Self::StreamAck),
            9 => Ok(Self::Close),
            10 => Ok(Self::Error),
            other => Err(NetworkError::InvalidMessageType(other)),
        }
    }

    /// Returns the wire `u16` representation.
    pub const fn as_u16(&self) -> u16 {
        *self as u16
    }
}

/// 36-byte binary header for UMH protocol frames.
///
/// Binary wire layout (all integers in big-endian):
/// - `[0..4]`:   Magic bytes (`b"UMHP"`)
/// - `[4..6]`:   Protocol version (`u16`)
/// - `[6..8]`:   Message type (`u16`)
/// - `[8..10]`:  Flags (`u16`)
/// - `[10..12]`: Reserved (`u16`)
/// - `[12..16]`: Stream ID (`u32`)
/// - `[16..24]`: Sequence number (`u64`)
/// - `[24..28]`: Payload length (`u32`)
/// - `[28..32]`: Payload checksum (`u32`, first 4 bytes of BLAKE3)
/// - `[32..36]`: Header checksum (`u32`, first 4 bytes of BLAKE3 over bytes `0..32`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    /// 4-byte magic marker.
    pub magic: [u8; 4],
    /// Protocol wire version.
    pub version: u16,
    /// Type of message.
    pub msg_type: MessageType,
    /// Bitflags (compression, encryption, fin).
    pub flags: u16,
    /// Reserved for future extensions (must be 0).
    pub reserved: u16,
    /// Multiplexed stream identifier (0 for session control).
    pub stream_id: u32,
    /// Monotonic sequence number.
    pub sequence: u64,
    /// Length of payload in bytes.
    pub payload_len: u32,
    /// 4-byte prefix of BLAKE3 hash of payload (0 if payload is empty).
    pub payload_checksum: u32,
    /// 4-byte prefix of BLAKE3 hash of bytes `0..32`.
    pub header_checksum: u32,
}

impl FrameHeader {
    /// Creates a new header and computes both payload and header checksums.
    pub fn new(
        msg_type: MessageType,
        flags: u16,
        stream_id: u32,
        sequence: u64,
        payload: &[u8],
    ) -> Result<Self> {
        if payload.len() > MAX_PAYLOAD_LEN {
            return Err(NetworkError::PayloadTooLarge {
                size: payload.len(),
                max_allowed: MAX_PAYLOAD_LEN,
            });
        }

        let payload_len = payload.len() as u32;
        let payload_checksum = compute_checksum(payload);

        let mut header = Self {
            magic: MAGIC,
            version: CURRENT_VERSION,
            msg_type,
            flags,
            reserved: 0,
            stream_id,
            sequence,
            payload_len,
            payload_checksum,
            header_checksum: 0,
        };

        // Compute header checksum over first 32 bytes
        let mut raw_32 = [0u8; 32];
        header.write_first_32(&mut raw_32);
        header.header_checksum = compute_checksum(&raw_32);

        Ok(header)
    }

    fn write_first_32(&self, dst: &mut [u8; 32]) {
        dst[0..4].copy_from_slice(&self.magic);
        dst[4..6].copy_from_slice(&self.version.to_be_bytes());
        dst[6..8].copy_from_slice(&self.msg_type.as_u16().to_be_bytes());
        dst[8..10].copy_from_slice(&self.flags.to_be_bytes());
        dst[10..12].copy_from_slice(&self.reserved.to_be_bytes());
        dst[12..16].copy_from_slice(&self.stream_id.to_be_bytes());
        dst[16..24].copy_from_slice(&self.sequence.to_be_bytes());
        dst[24..28].copy_from_slice(&self.payload_len.to_be_bytes());
        dst[28..32].copy_from_slice(&self.payload_checksum.to_be_bytes());
    }

    /// Serializes the 36-byte header to a byte buffer.
    pub fn write_to(&self, dst: &mut [u8; HEADER_LEN]) {
        let mut raw_32 = [0u8; 32];
        self.write_first_32(&mut raw_32);
        dst[0..32].copy_from_slice(&raw_32);
        dst[32..36].copy_from_slice(&self.header_checksum.to_be_bytes());
    }
}

/// A complete framed packet containing header and body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// 36-byte verified header.
    pub header: FrameHeader,
    /// Byte buffer payload.
    pub payload: Bytes,
}

impl Frame {
    /// Constructs a new Frame with automatically computed checksums.
    pub fn new(
        msg_type: MessageType,
        stream_id: u32,
        sequence: u64,
        payload: Bytes,
    ) -> Result<Self> {
        let header = FrameHeader::new(msg_type, FLAG_NONE, stream_id, sequence, &payload)?;
        Ok(Self { header, payload })
    }

    /// Constructs a Frame with explicit flags.
    pub fn with_flags(
        msg_type: MessageType,
        flags: u16,
        stream_id: u32,
        sequence: u64,
        payload: Bytes,
    ) -> Result<Self> {
        let header = FrameHeader::new(msg_type, flags, stream_id, sequence, &payload)?;
        Ok(Self { header, payload })
    }

    /// Constructs a keep-alive Ping frame.
    pub fn ping(sequence: u64) -> Self {
        Self::new(MessageType::Ping, 0, sequence, Bytes::new())
            .expect("Ping frame construction must never fail")
    }

    /// Constructs a keep-alive Pong frame responding to a Ping.
    pub fn pong(sequence: u64) -> Self {
        Self::new(MessageType::Pong, 0, sequence, Bytes::new())
            .expect("Pong frame construction must never fail")
    }

    /// Constructs a graceful Close frame.
    pub fn close(stream_id: u32, sequence: u64) -> Self {
        Self::with_flags(
            MessageType::Close,
            FLAG_FIN,
            stream_id,
            sequence,
            Bytes::new(),
        )
        .expect("Close frame construction must never fail")
    }

    /// Constructs an Error notification frame.
    pub fn error(stream_id: u32, sequence: u64, message: &str) -> Self {
        Self::new(
            MessageType::Error,
            stream_id,
            sequence,
            Bytes::copy_from_slice(message.as_bytes()),
        )
        .expect("Error frame construction must never fail")
    }

    /// Constructs a data stream frame.
    pub fn data(stream_id: u32, sequence: u64, payload: Bytes) -> Result<Self> {
        Self::new(MessageType::DataStream, stream_id, sequence, payload)
    }

    /// Encodes this frame into a `BytesMut` buffer.
    pub fn encode(&self, out: &mut BytesMut) {
        out.reserve(HEADER_LEN + self.payload.len());
        let mut header_bytes = [0u8; HEADER_LEN];
        self.header.write_to(&mut header_bytes);
        out.put_slice(&header_bytes);
        out.put_slice(&self.payload);
    }

    /// Serializes this frame directly to an immutable `Bytes` buffer.
    pub fn to_bytes(&self) -> Bytes {
        let mut buf = BytesMut::with_capacity(HEADER_LEN + self.payload.len());
        self.encode(&mut buf);
        buf.freeze()
    }

    /// Decodes a frame from a mutable streaming buffer.
    ///
    /// Returns:
    /// - `Ok(Some(frame))` if a complete valid frame was parsed (and advances `src`).
    /// - `Ok(None)` if more bytes are needed from the socket before a frame can be completed.
    /// - `Err(...)` if a protocol violation or corrupted checksum was detected.
    pub fn decode(src: &mut BytesMut) -> Result<Option<Self>> {
        // Fast-fail if protocol magic does not match
        if src.len() >= 4 && src[0..4] != MAGIC {
            return Err(NetworkError::Framing(format!(
                "Invalid protocol magic: expected {:?}, got {:?}",
                MAGIC,
                &src[0..4]
            )));
        }

        if src.len() < HEADER_LEN {
            return Ok(None);
        }

        // 2. Verify header checksum
        let expected_header_checksum = u32::from_be_bytes(
            src[32..36]
                .try_into()
                .map_err(|_| NetworkError::Framing("Header length slice error".into()))?,
        );
        let computed_header_checksum = compute_checksum(&src[0..32]);
        if computed_header_checksum != expected_header_checksum {
            return Err(NetworkError::HeaderChecksumMismatch);
        }

        // 3. Extract header fields
        let version = u16::from_be_bytes([src[4], src[5]]);
        if version > CURRENT_VERSION {
            return Err(NetworkError::UnsupportedVersion(version));
        }

        let raw_type = u16::from_be_bytes([src[6], src[7]]);
        let msg_type = MessageType::from_u16(raw_type)?;
        let flags = u16::from_be_bytes([src[8], src[9]]);
        let reserved = u16::from_be_bytes([src[10], src[11]]);
        let stream_id = u32::from_be_bytes([src[12], src[13], src[14], src[15]]);
        let sequence = u64::from_be_bytes([
            src[16], src[17], src[18], src[19], src[20], src[21], src[22], src[23],
        ]);
        let payload_len = u32::from_be_bytes([src[24], src[25], src[26], src[27]]) as usize;
        let payload_checksum = u32::from_be_bytes([src[28], src[29], src[30], src[31]]);

        // 4. Enforce payload size ceiling
        if payload_len > MAX_PAYLOAD_LEN {
            return Err(NetworkError::PayloadTooLarge {
                size: payload_len,
                max_allowed: MAX_PAYLOAD_LEN,
            });
        }

        let total_frame_len = HEADER_LEN + payload_len;
        if src.len() < total_frame_len {
            // Buffer does not yet contain the complete payload; await more bytes
            src.reserve(total_frame_len - src.len());
            return Ok(None);
        }

        // 5. Consume header and extract payload
        src.advance(HEADER_LEN);
        let payload = src.split_to(payload_len).freeze();

        // 6. Verify payload checksum
        let computed_payload_checksum = compute_checksum(&payload);
        if computed_payload_checksum != payload_checksum {
            return Err(NetworkError::TamperedPayload);
        }

        let header = FrameHeader {
            magic: MAGIC,
            version,
            msg_type,
            flags,
            reserved,
            stream_id,
            sequence,
            payload_len: payload_len as u32,
            payload_checksum,
            header_checksum: expected_header_checksum,
        };

        Ok(Some(Self { header, payload }))
    }
}

/// Computes a 32-bit checksum prefix from the BLAKE3 hash of `data`.
/// Returns 0 for empty data.
fn compute_checksum(data: &[u8]) -> u32 {
    if data.is_empty() {
        return 0;
    }
    let hash = blake3::hash(data);
    let bytes = hash.as_bytes();
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_header_checksum_and_encoding() {
        let payload = Bytes::from_static(b"Hello Universal Media Hub!");
        let frame = Frame::new(MessageType::DataStream, 42, 1001, payload.clone()).unwrap();

        assert_eq!(frame.header.magic, MAGIC);
        assert_eq!(frame.header.version, CURRENT_VERSION);
        assert_eq!(frame.header.msg_type, MessageType::DataStream);
        assert_eq!(frame.header.stream_id, 42);
        assert_eq!(frame.header.sequence, 1001);
        assert_eq!(frame.header.payload_len, payload.len() as u32);
        assert_ne!(frame.header.payload_checksum, 0);
        assert_ne!(frame.header.header_checksum, 0);

        let mut buf = BytesMut::new();
        frame.encode(&mut buf);
        assert_eq!(buf.len(), HEADER_LEN + payload.len());

        let decoded = Frame::decode(&mut buf)
            .unwrap()
            .expect("frame should decode");
        assert_eq!(decoded.header, frame.header);
        assert_eq!(decoded.payload, payload);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_decode_partial_chunks() {
        let payload = Bytes::from(vec![0xAB; 256]);
        let frame = Frame::new(MessageType::DataStream, 1, 1, payload.clone()).unwrap();
        let encoded = frame.to_bytes();

        let mut buf = BytesMut::new();

        // Feed first 10 bytes (partial header)
        buf.put_slice(&encoded[0..10]);
        assert!(Frame::decode(&mut buf).unwrap().is_none());

        // Feed rest of header
        buf.put_slice(&encoded[10..HEADER_LEN]);
        assert!(Frame::decode(&mut buf).unwrap().is_none());

        // Feed half of payload
        buf.put_slice(&encoded[HEADER_LEN..HEADER_LEN + 100]);
        assert!(Frame::decode(&mut buf).unwrap().is_none());

        // Feed remaining payload
        buf.put_slice(&encoded[HEADER_LEN + 100..]);
        let decoded = Frame::decode(&mut buf)
            .unwrap()
            .expect("should decode full frame");
        assert_eq!(decoded.payload, payload);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_corrupted_header_checksum() {
        let frame = Frame::ping(1);
        let mut bytes = frame.to_bytes().to_vec();

        // Corrupt sequence number in header
        bytes[16] ^= 0xFF;

        let mut buf = BytesMut::from(&bytes[..]);
        let err = Frame::decode(&mut buf).unwrap_err();
        assert!(matches!(err, NetworkError::HeaderChecksumMismatch));
    }

    #[test]
    fn test_corrupted_payload_checksum() {
        let payload = Bytes::from_static(b"Genuine Payload");
        let frame = Frame::new(MessageType::DataStream, 1, 1, payload).unwrap();
        let mut bytes = frame.to_bytes().to_vec();

        // Corrupt payload byte
        bytes[HEADER_LEN + 2] ^= 0x42;

        let mut buf = BytesMut::from(&bytes[..]);
        let err = Frame::decode(&mut buf).unwrap_err();
        assert!(matches!(err, NetworkError::TamperedPayload));
    }

    #[test]
    fn test_invalid_magic() {
        let mut buf = BytesMut::from(&b"BADM12345678901234567890123456789012"[..]);
        let err = Frame::decode(&mut buf).unwrap_err();
        assert!(matches!(err, NetworkError::Framing(_)));
    }

    #[test]
    fn test_oversized_payload_rejected() {
        let huge_len = (MAX_PAYLOAD_LEN + 1) as u32;
        let mut header = FrameHeader {
            magic: MAGIC,
            version: CURRENT_VERSION,
            msg_type: MessageType::DataStream,
            flags: FLAG_NONE,
            reserved: 0,
            stream_id: 1,
            sequence: 1,
            payload_len: huge_len,
            payload_checksum: 0,
            header_checksum: 0,
        };
        let mut raw_32 = [0u8; 32];
        header.write_first_32(&mut raw_32);
        header.header_checksum = compute_checksum(&raw_32);

        let mut buf = BytesMut::new();
        let mut header_bytes = [0u8; HEADER_LEN];
        header.write_to(&mut header_bytes);
        buf.put_slice(&header_bytes);

        let err = Frame::decode(&mut buf).unwrap_err();
        assert!(matches!(err, NetworkError::PayloadTooLarge { .. }));
    }
}
