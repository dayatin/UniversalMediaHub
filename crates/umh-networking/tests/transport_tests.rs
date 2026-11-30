//! Integration Test Suite for UMH Transport Layer & Packet Framing Protocol.
//!
//! Covers:
//! - Frame serialization/deserialization across all 10 `MessageType` variants.
//! - Multiplexed stream IDs, sequence numbers, and flag permutations.
//! - Header and payload BLAKE3 checksum verification and anti-tamper gates.
//! - Fragmented buffer streaming reassembly and partial-chunk parsing.
//! - Memory exhaustion DOS protection via 16 MB payload ceiling.
//! - Full-duplex bidirectional communication over `MemoryTransport`.
//! - Live TCP loopback transport over `127.0.0.1` with `TcpTransport`.
//! - Heartbeat supervisor keep-alive tracking and stall detection (NFR-REL-003).

use bytes::{BufMut, Bytes, BytesMut};
use std::time::Duration;
use tokio::net::TcpListener;
use umh_networking::framing::{
    Frame, FrameHeader, MessageType, CURRENT_VERSION, FLAG_COMPRESSED, FLAG_ENCRYPTED, FLAG_FIN,
    FLAG_NONE, FLAG_URGENT, HEADER_LEN, MAGIC, MAX_PAYLOAD_LEN,
};
use umh_networking::heartbeat::{HeartbeatConfig, HeartbeatSupervisor};
use umh_networking::state::{ConnectionState, ConnectionTracker};
use umh_networking::transport::{AsyncTransport, MemoryTransport, TcpTransport};
use umh_networking::NetworkError;

#[test]
fn test_all_message_types_framing_roundtrip() {
    let types = [
        MessageType::Handshake,
        MessageType::HandshakeAck,
        MessageType::Ping,
        MessageType::Pong,
        MessageType::TicketAdmission,
        MessageType::TicketAck,
        MessageType::DataStream,
        MessageType::StreamAck,
        MessageType::Close,
        MessageType::Error,
    ];

    for (idx, msg_type) in types.iter().enumerate() {
        let payload_str = format!("Payload for message type #{:?}", msg_type);
        let payload = Bytes::copy_from_slice(payload_str.as_bytes());
        let stream_id = (idx as u32) + 1;
        let seq = 1000 + (idx as u64);

        let frame = Frame::new(*msg_type, stream_id, seq, payload.clone()).unwrap();
        assert_eq!(frame.header.msg_type, *msg_type);
        assert_eq!(frame.header.stream_id, stream_id);
        assert_eq!(frame.header.sequence, seq);
        assert_eq!(frame.header.payload_len, payload.len() as u32);

        let mut buf = BytesMut::new();
        frame.encode(&mut buf);
        assert_eq!(buf.len(), HEADER_LEN + payload.len());

        let decoded = Frame::decode(&mut buf).unwrap().expect("frame must decode");
        assert_eq!(decoded.header, frame.header);
        assert_eq!(decoded.payload, payload);
        assert!(buf.is_empty());
    }
}

#[test]
fn test_flag_permutations_and_empty_payload() {
    let flags_to_test = [
        FLAG_NONE,
        FLAG_COMPRESSED,
        FLAG_ENCRYPTED,
        FLAG_URGENT,
        FLAG_FIN,
        FLAG_COMPRESSED | FLAG_ENCRYPTED,
        FLAG_URGENT | FLAG_FIN,
    ];

    for &flags in &flags_to_test {
        let frame = Frame::with_flags(MessageType::StreamAck, flags, 77, 42, Bytes::new()).unwrap();

        assert_eq!(frame.header.flags, flags);
        assert_eq!(frame.header.payload_len, 0);
        assert_eq!(frame.header.payload_checksum, 0);

        let mut buf = BytesMut::new();
        frame.encode(&mut buf);
        assert_eq!(buf.len(), HEADER_LEN);

        let decoded = Frame::decode(&mut buf)
            .unwrap()
            .expect("empty frame must decode");
        assert_eq!(decoded.header.flags, flags);
        assert_eq!(decoded.payload.len(), 0);
    }
}

#[test]
fn test_fragmented_stream_reassembly_byte_by_byte() {
    let payload = Bytes::from(vec![0x7A; 1024]);
    let frame = Frame::new(MessageType::DataStream, 1, 99, payload.clone()).unwrap();
    let wire_bytes = frame.to_bytes();

    let mut streaming_buf = BytesMut::new();

    // Feed one byte at a time to verify streaming reassembly resilience
    for (i, &byte) in wire_bytes.iter().enumerate() {
        streaming_buf.put_u8(byte);
        let maybe_frame = Frame::decode(&mut streaming_buf).unwrap();

        if i + 1 < wire_bytes.len() {
            assert!(
                maybe_frame.is_none(),
                "Frame must not decode before all {} bytes are received (at byte {})",
                wire_bytes.len(),
                i + 1
            );
        } else {
            let complete_frame = maybe_frame.expect("Frame must decode on exact final byte");
            assert_eq!(complete_frame.header.sequence, 99);
            assert_eq!(complete_frame.payload, payload);
            assert!(streaming_buf.is_empty());
        }
    }
}

#[test]
fn test_tamper_detection_header_corruption() {
    let payload = Bytes::from_static(b"Financial audit ledger transaction");
    let frame = Frame::new(MessageType::DataStream, 5, 200, payload).unwrap();
    let wire = frame.to_bytes();

    // Test tampering with each single byte in the 32-byte protected header
    for byte_idx in 0..32 {
        let mut corrupted = wire.to_vec();
        corrupted[byte_idx] ^= 0x01; // flip single bit

        let mut buf = BytesMut::from(&corrupted[..]);
        let err = Frame::decode(&mut buf);
        assert!(
            err.is_err(),
            "Corruption at header byte {} must trigger error",
            byte_idx
        );
    }
}

#[test]
fn test_tamper_detection_payload_corruption() {
    let payload = Bytes::from_static(b"Confidential media streaming token");
    let frame = Frame::new(MessageType::DataStream, 1, 50, payload).unwrap();
    let wire = frame.to_bytes();

    // Corrupt payload byte
    let mut corrupted = wire.to_vec();
    corrupted[HEADER_LEN + 5] ^= 0x55;

    let mut buf = BytesMut::from(&corrupted[..]);
    let err = Frame::decode(&mut buf).unwrap_err();
    assert!(matches!(err, NetworkError::TamperedPayload));
}

#[test]
fn test_magic_mismatch_immediate_rejection() {
    let mut buf = BytesMut::from(&b"HTTP/1.1 200 OK\r\nContent-Type: text"[..]);
    let err = Frame::decode(&mut buf).unwrap_err();
    assert!(matches!(err, NetworkError::Framing(_)));
}

#[test]
fn test_payload_ceiling_dos_defense() {
    let header = FrameHeader {
        magic: MAGIC,
        version: CURRENT_VERSION,
        msg_type: MessageType::DataStream,
        flags: FLAG_NONE,
        reserved: 0,
        stream_id: 1,
        sequence: 1,
        payload_len: (MAX_PAYLOAD_LEN + 1) as u32,
        payload_checksum: 0,
        header_checksum: 0,
    };
    let mut raw_32 = [0u8; 32];
    let mut raw_bytes = [0u8; HEADER_LEN];
    // Copy into 32 bytes
    raw_32[0..4].copy_from_slice(&header.magic);
    raw_32[4..6].copy_from_slice(&header.version.to_be_bytes());
    raw_32[6..8].copy_from_slice(&header.msg_type.as_u16().to_be_bytes());
    raw_32[8..10].copy_from_slice(&header.flags.to_be_bytes());
    raw_32[10..12].copy_from_slice(&header.reserved.to_be_bytes());
    raw_32[12..16].copy_from_slice(&header.stream_id.to_be_bytes());
    raw_32[16..24].copy_from_slice(&header.sequence.to_be_bytes());
    raw_32[24..28].copy_from_slice(&header.payload_len.to_be_bytes());
    raw_32[28..32].copy_from_slice(&header.payload_checksum.to_be_bytes());

    let h_hash = blake3::hash(&raw_32);
    let h_cs = u32::from_be_bytes([
        h_hash.as_bytes()[0],
        h_hash.as_bytes()[1],
        h_hash.as_bytes()[2],
        h_hash.as_bytes()[3],
    ]);

    raw_bytes[0..32].copy_from_slice(&raw_32);
    raw_bytes[32..36].copy_from_slice(&h_cs.to_be_bytes());

    let mut buf = BytesMut::from(&raw_bytes[..]);
    let err = Frame::decode(&mut buf).unwrap_err();
    assert!(matches!(err, NetworkError::PayloadTooLarge { .. }));
}

#[tokio::test]
async fn test_memory_transport_full_duplex_session() {
    let (mut client, mut server) = MemoryTransport::pair(2 * 1024 * 1024);

    // 1. Client sends Handshake
    let hs_frame = Frame::new(
        MessageType::Handshake,
        0,
        1,
        Bytes::from_static(b"ClientHello:UMH-DEV-1234"),
    )
    .unwrap();
    client.send_frame(&hs_frame).await.unwrap();

    let server_recv = server.recv_frame().await.unwrap().expect("handshake frame");
    assert_eq!(server_recv.header.msg_type, MessageType::Handshake);
    assert_eq!(
        server_recv.payload,
        Bytes::from_static(b"ClientHello:UMH-DEV-1234")
    );

    // 2. Server responds with HandshakeAck
    let ack_frame = Frame::new(
        MessageType::HandshakeAck,
        0,
        1,
        Bytes::from_static(b"ServerAck:SessionEstablished"),
    )
    .unwrap();
    server.send_frame(&ack_frame).await.unwrap();

    let client_recv = client.recv_frame().await.unwrap().expect("handshake ack");
    assert_eq!(client_recv.header.msg_type, MessageType::HandshakeAck);

    // 3. Bidirectional data stream transmission
    let client_chunk = Bytes::from(vec![0xAA; 32768]);
    let data_frame = Frame::data(10, 1, client_chunk.clone()).unwrap();
    client.send_frame(&data_frame).await.unwrap();

    let server_chunk = server.recv_frame().await.unwrap().expect("data frame");
    assert_eq!(server_chunk.header.stream_id, 10);
    assert_eq!(server_chunk.payload, client_chunk);

    // Server acknowledges chunk
    let stream_ack = Frame::new(MessageType::StreamAck, 10, 1, Bytes::new()).unwrap();
    server.send_frame(&stream_ack).await.unwrap();

    let client_ack = client.recv_frame().await.unwrap().expect("stream ack");
    assert_eq!(client_ack.header.msg_type, MessageType::StreamAck);
    assert_eq!(client_ack.header.stream_id, 10);

    // 4. Ping-Pong keep-alive
    client.send_frame(&Frame::ping(50)).await.unwrap();
    let ping = server.recv_frame().await.unwrap().expect("ping frame");
    assert_eq!(ping.header.msg_type, MessageType::Ping);
    assert_eq!(ping.header.sequence, 50);

    server.send_frame(&Frame::pong(50)).await.unwrap();
    let pong = client.recv_frame().await.unwrap().expect("pong frame");
    assert_eq!(pong.header.msg_type, MessageType::Pong);
    assert_eq!(pong.header.sequence, 50);

    // 5. Graceful termination
    client.send_frame(&Frame::close(0, 51)).await.unwrap();
    client.close().await.unwrap();

    let close = server.recv_frame().await.unwrap().expect("close frame");
    assert_eq!(close.header.msg_type, MessageType::Close);

    let eof = server.recv_frame().await.unwrap();
    assert!(eof.is_none());

    // Verify telemetry
    assert_eq!(client.tracker().frames_sent(), 4);
    assert_eq!(client.tracker().frames_received(), 3);
    assert!(client.tracker().bytes_sent() > 32768);
}

#[tokio::test]
async fn test_tcp_transport_live_loopback() {
    // Bind to arbitrary loopback port
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_addr = listener.local_addr().unwrap();

    // Spawn server accept task
    let server_handle = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut server_transport = TcpTransport::from_stream(socket).unwrap();

        // Expect ping
        let frame = server_transport
            .recv_frame()
            .await
            .unwrap()
            .expect("ping frame");
        assert_eq!(frame.header.msg_type, MessageType::Ping);
        assert_eq!(frame.header.sequence, 777);

        // Send pong
        server_transport
            .send_frame(&Frame::pong(777))
            .await
            .unwrap();

        // Expect large data stream frame
        let data = server_transport
            .recv_frame()
            .await
            .unwrap()
            .expect("data frame");
        assert_eq!(data.header.msg_type, MessageType::DataStream);
        assert_eq!(data.payload.len(), 128 * 1024);

        // Send close
        server_transport
            .send_frame(&Frame::close(0, 1))
            .await
            .unwrap();
        server_transport.close().await.unwrap();
    });

    // Client connects
    let mut client_transport = TcpTransport::connect(server_addr).await.unwrap();
    assert_eq!(
        client_transport.tracker().state(),
        ConnectionState::Established
    );
    assert!(client_transport.local_addr().is_some());
    assert_eq!(client_transport.peer_addr().unwrap(), server_addr);

    // Send ping
    client_transport
        .send_frame(&Frame::ping(777))
        .await
        .unwrap();

    // Receive pong
    let pong = client_transport
        .recv_frame()
        .await
        .unwrap()
        .expect("pong frame");
    assert_eq!(pong.header.msg_type, MessageType::Pong);
    assert_eq!(pong.header.sequence, 777);

    // Send 128 KB payload
    let large_payload = Bytes::from(vec![0xEF; 128 * 1024]);
    client_transport
        .send_frame(&Frame::data(1, 1, large_payload).unwrap())
        .await
        .unwrap();

    // Receive close
    let close = client_transport
        .recv_frame()
        .await
        .unwrap()
        .expect("close frame");
    assert_eq!(close.header.msg_type, MessageType::Close);

    // Receive EOF
    let eof = client_transport.recv_frame().await.unwrap();
    assert!(eof.is_none());
    assert_eq!(client_transport.tracker().state(), ConnectionState::Closed);

    server_handle.await.unwrap();
}

#[tokio::test]
async fn test_heartbeat_supervisor_roaming_failover_sla() {
    // NFR-REL-003: Keep-alive interval 1.0s, stall timeout 2.0s
    let config = HeartbeatConfig {
        ping_interval: Duration::from_millis(50),
        timeout: Duration::from_millis(150),
        max_missed_pings: 2,
    };

    let mut supervisor = HeartbeatSupervisor::new(config);
    assert!(supervisor.should_send_ping());

    // Send Ping 1
    supervisor.record_ping_sent(1);
    assert!(!supervisor.should_send_ping());
    assert!(!supervisor.is_stalled());

    // Advance 60ms: Ping 2 should now be sent
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert!(supervisor.should_send_ping());
    supervisor.record_ping_sent(2);

    // Missed 2 pings, but timeout (150ms) not reached yet
    assert!(!supervisor.is_stalled());

    // Wait until timeout (150ms from start) passes
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        supervisor.is_stalled(),
        "Connection must be marked stalled after missing pings and exceeding timeout threshold"
    );

    // Once peer responds with pong, stall condition resolves and RTT is measured
    supervisor.record_pong_received(2);
    assert!(
        !supervisor.is_stalled(),
        "Pong must restore healthy connection status"
    );
    assert!(
        supervisor.latest_rtt().is_some(),
        "RTT must be calculated from matching sequence"
    );
}

#[test]
fn test_connection_tracker_invariants() {
    let mut tracker = ConnectionTracker::new();
    assert_eq!(tracker.state(), ConnectionState::Disconnected);

    // Disconnected -> Connecting -> Handshaking -> Established -> Closing -> Closed
    assert!(tracker.transition_to(ConnectionState::Connecting).is_ok());
    assert!(tracker.transition_to(ConnectionState::Handshaking).is_ok());
    assert!(tracker.transition_to(ConnectionState::Established).is_ok());
    assert!(tracker.uptime().is_some());

    // Recording traffic
    tracker.record_sent(5000);
    tracker.record_received(8000);
    assert_eq!(tracker.bytes_sent(), 5000);
    assert_eq!(tracker.bytes_received(), 8000);
    assert_eq!(tracker.frames_sent(), 1);
    assert_eq!(tracker.frames_received(), 1);

    // Illegal jump: Established -> Connecting (must fail)
    assert!(tracker.transition_to(ConnectionState::Connecting).is_err());

    // Graceful close
    assert!(tracker.transition_to(ConnectionState::Closing).is_ok());
    assert!(tracker.transition_to(ConnectionState::Closed).is_ok());
    assert!(tracker.uptime().is_none());
}
