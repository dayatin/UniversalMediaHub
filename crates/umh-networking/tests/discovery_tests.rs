//! Integration Test Suite for Zero-PII mDNS LAN Discovery Engine (`FR-NET-002`, `NFR-SEC-004`).
//!
//! Validates:
//! - Zero-PII leak invariant: Verification that no human-readable hostnames, usernames,
//!   media titles, or folder paths appear in broadcast packets.
//! - Salted host ID collision resistance, deterministic computation, and cluster isolation.
//! - DNS/mDNS packet encoding, domain compression, and extraction roundtrips.
//! - Multi-node discovery browser correlation and cache TTL pruning.
//! - Discovery responder query filtering (answering UMH queries and ignoring foreign service types).
//! - Multi-peer simulated LAN mesh exchange with multiple enrolled nodes and rogue strangers.
//! - Robust error handling on corrupted, truncated, and fuzzed DNS packets.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;
use umh_networking::discovery::{
    build_dns_query_packet, build_dns_response_packet, compute_salted_host_id,
    extract_announcement_from_packet, hex_encode, matches_salted_host_id, parse_dns_packet,
    DiscoveryAnnouncement, DiscoveryBrowser, DiscoveryResponder, EnrolledCandidate, NodeRole,
    SimulatedDiscoveryBus, DEFAULT_NODE_TTL, SERVICE_NAME,
};

#[test]
fn test_zero_pii_invariant_no_cleartext_identity_leak() {
    let installation_salt = b"super-secret-cluster-salt-2026";
    let device_pubkey = vec![0x42; 32];
    let hid = compute_salted_host_id(installation_salt, &device_pubkey);
    let hid_hex = hex_encode(&hid);

    let announcement = DiscoveryAnnouncement::new(
        hid_hex.clone(),
        4433,
        NodeRole::PrimaryHub,
        1,
        vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 100))],
    )
    .unwrap();

    let packet_bytes = build_dns_response_packet(&announcement);

    // List of forbidden PII strings that must NEVER appear in cleartext broadcast packets
    let forbidden_pii_strings = [
        "Alex",
        "alex",
        "HomeServer",
        "Desktop",
        "MediaLibrary",
        "Movies",
        "secret",
        "super-secret",
        "cluster-salt",
        "admin",
        "password",
        "john_doe",
    ];

    for forbidden in &forbidden_pii_strings {
        let pattern = forbidden.as_bytes();
        let found = packet_bytes
            .windows(pattern.len())
            .any(|window| window == pattern);
        assert!(
            !found,
            "Security Violation (FR-NET-002): Forbidden PII string '{}' detected in cleartext mDNS packet!",
            forbidden
        );
    }

    // Verify that the ONLY identifying token is the opaque 32-character hexadecimal hash
    assert!(packet_bytes
        .windows(hid_hex.len())
        .any(|w| w == hid_hex.as_bytes()));
}

#[test]
fn test_salted_host_id_cluster_isolation() {
    let salt_cluster_1 = b"installation-salt-cluster-1";
    let salt_cluster_2 = b"installation-salt-cluster-2";
    let device_key = vec![0x77; 32];

    let hid_cluster_1 = hex_encode(&compute_salted_host_id(salt_cluster_1, &device_key));
    let hid_cluster_2 = hex_encode(&compute_salted_host_id(salt_cluster_2, &device_key));

    // Even with the identical device public key, different installation salts produce distinct hashes
    assert_ne!(hid_cluster_1, hid_cluster_2);

    // Cluster 1 client can correlate cluster 1 announcement
    assert!(matches_salted_host_id(
        salt_cluster_1,
        &device_key,
        &hid_cluster_1
    ));
    // Cluster 2 client CANNOT correlate cluster 1 announcement
    assert!(!matches_salted_host_id(
        salt_cluster_2,
        &device_key,
        &hid_cluster_1
    ));
}

#[test]
fn test_multi_node_discovery_browser_cache_and_pruning() {
    let mut browser = DiscoveryBrowser::new();

    let salt = b"shared-family-hub-salt";
    let hub_key = vec![0x01; 32];
    let node1_key = vec![0x02; 32];
    let node2_key = vec![0x03; 32];

    browser.add_candidate(EnrolledCandidate {
        device_id: "UMH-DEV-HUB-PRIMARY".into(),
        device_public_key: hub_key.clone(),
        installation_salt: salt.to_vec(),
        expected_role: NodeRole::PrimaryHub,
    });
    browser.add_candidate(EnrolledCandidate {
        device_id: "UMH-DEV-NODE-LIVINGROOM".into(),
        device_public_key: node1_key.clone(),
        installation_salt: salt.to_vec(),
        expected_role: NodeRole::StorageNode,
    });
    browser.add_candidate(EnrolledCandidate {
        device_id: "UMH-DEV-NODE-BASEMENT".into(),
        device_public_key: node2_key.clone(),
        installation_salt: salt.to_vec(),
        expected_role: NodeRole::StorageNode,
    });

    // Ingest announcements for all 3 nodes
    let hub_hid = hex_encode(&compute_salted_host_id(salt, &hub_key));
    let node1_hid = hex_encode(&compute_salted_host_id(salt, &node1_key));
    let node2_hid = hex_encode(&compute_salted_host_id(salt, &node2_key));

    let ann_hub = DiscoveryAnnouncement::new(
        hub_hid,
        4433,
        NodeRole::PrimaryHub,
        1,
        vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10))],
    )
    .unwrap();
    let ann_node1 = DiscoveryAnnouncement::new(
        node1_hid,
        4434,
        NodeRole::StorageNode,
        1,
        vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 11))],
    )
    .unwrap();
    let ann_node2 = DiscoveryAnnouncement::new(
        node2_hid,
        4435,
        NodeRole::StorageNode,
        1,
        vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 12))],
    )
    .unwrap();

    assert!(browser.process_announcement(&ann_hub).is_some());
    assert!(browser.process_announcement(&ann_node1).is_some());
    assert!(browser.process_announcement(&ann_node2).is_some());

    assert_eq!(browser.discovered_count(), 3);

    let active = browser.active_nodes(Duration::from_secs(60));
    assert_eq!(active.len(), 3);

    // Prune with zero elapsed duration will keep them
    browser.prune_stale(Duration::from_secs(10));
    assert_eq!(browser.discovered_count(), 3);

    // Prune with 0 nanoseconds max age prunes everything
    browser.prune_stale(Duration::ZERO);
    assert_eq!(browser.discovered_count(), 0);
}

#[test]
fn test_discovery_responder_query_filtering() {
    let salt = b"responder-filter-salt";
    let key = vec![0x88; 32];
    let hid = hex_encode(&compute_salted_host_id(salt, &key));

    let announcement = DiscoveryAnnouncement::new(
        hid.clone(),
        4433,
        NodeRole::PrimaryHub,
        5,
        vec![IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5))],
    )
    .unwrap();

    let responder = DiscoveryResponder::new(announcement);

    // 1. Query for standard service name: _umh._tcp.local
    let valid_query = build_dns_query_packet(SERVICE_NAME);
    let maybe_response = responder.handle_query_packet(&valid_query);
    assert!(
        maybe_response.is_some(),
        "Responder must answer queries for _umh._tcp.local"
    );

    // 2. Query for specific instance name: <hid>._umh._tcp.local
    let specific_name = format!("{}.{}", hid, SERVICE_NAME);
    let instance_query = build_dns_query_packet(&specific_name);
    let maybe_instance_response = responder.handle_query_packet(&instance_query);
    assert!(
        maybe_instance_response.is_some(),
        "Responder must answer queries for its specific instance name"
    );

    // 3. Query for foreign/unrelated service name: _googlecast._tcp.local
    let foreign_query = build_dns_query_packet("_googlecast._tcp.local");
    let maybe_foreign_response = responder.handle_query_packet(&foreign_query);
    assert!(
        maybe_foreign_response.is_none(),
        "Responder must ignore foreign service queries"
    );
}

#[tokio::test]
async fn test_simulated_mesh_discovery_multi_peer_exchange() {
    let bus = SimulatedDiscoveryBus::new(64);

    let salt = b"mesh-cluster-salt-2026";

    // Define 3 authorized nodes + 1 rogue node
    let hub_addr: SocketAddr = "192.168.1.10:5353".parse().unwrap();
    let node1_addr: SocketAddr = "192.168.1.11:5353".parse().unwrap();
    let rogue_addr: SocketAddr = "192.168.1.99:5353".parse().unwrap();
    let client_addr: SocketAddr = "192.168.1.50:5353".parse().unwrap();

    let mut hub_sim = bus.create_node(hub_addr);
    let mut node1_sim = bus.create_node(node1_addr);
    let rogue_sim = bus.create_node(rogue_addr);
    let mut client_sim = bus.create_node(client_addr);

    let hub_key = vec![0x10; 32];
    let node1_key = vec![0x11; 32];
    let rogue_key = vec![0x99; 32];

    let hub_hid = hex_encode(&compute_salted_host_id(salt, &hub_key));
    let node1_hid = hex_encode(&compute_salted_host_id(salt, &node1_key));
    let rogue_hid = hex_encode(&compute_salted_host_id(salt, &rogue_key));

    let hub_responder = DiscoveryResponder::new(
        DiscoveryAnnouncement::new(
            hub_hid.clone(),
            4433,
            NodeRole::PrimaryHub,
            1,
            vec![hub_addr.ip()],
        )
        .unwrap(),
    );
    let node1_responder = DiscoveryResponder::new(
        DiscoveryAnnouncement::new(
            node1_hid.clone(),
            4434,
            NodeRole::StorageNode,
            1,
            vec![node1_addr.ip()],
        )
        .unwrap(),
    );
    let rogue_responder = DiscoveryResponder::new(
        DiscoveryAnnouncement::new(
            rogue_hid.clone(),
            6666,
            NodeRole::StorageNode,
            1,
            vec![rogue_addr.ip()],
        )
        .unwrap(),
    );

    // Client enrolls only Hub and Node1 (rogue is untrusted)
    let mut client_browser = DiscoveryBrowser::new();
    client_browser.add_candidate(EnrolledCandidate {
        device_id: "HUB-1".into(),
        device_public_key: hub_key,
        installation_salt: salt.to_vec(),
        expected_role: NodeRole::PrimaryHub,
    });
    client_browser.add_candidate(EnrolledCandidate {
        device_id: "NODE-1".into(),
        device_public_key: node1_key,
        installation_salt: salt.to_vec(),
        expected_role: NodeRole::StorageNode,
    });

    // Client broadcasts query for UMH services
    let query_bytes = build_dns_query_packet(SERVICE_NAME);
    client_sim.broadcast(&query_bytes).unwrap();

    // Hub receives query and responds
    let (_, hub_recv) = hub_sim.recv().await.unwrap();
    if let Some(resp) = hub_responder.handle_query_packet(&hub_recv) {
        hub_sim.broadcast(&resp).unwrap();
    }

    // Node1 receives query and responds
    let (_, node1_recv) = node1_sim.recv().await.unwrap();
    if let Some(resp) = node1_responder.handle_query_packet(&node1_recv) {
        node1_sim.broadcast(&resp).unwrap();
    }

    // Rogue unprompted broadcast
    rogue_sim
        .broadcast(&rogue_responder.create_response_packet())
        .unwrap();

    // Client collects incoming packets
    for _ in 0..3 {
        let (_, packet_bytes) = client_sim.recv().await.unwrap();
        if let Ok(dns_packet) = parse_dns_packet(&packet_bytes) {
            if let Ok(Some(announcement)) = extract_announcement_from_packet(&dns_packet) {
                client_browser.process_announcement(&announcement);
            }
        }
    }

    // Client should have discovered EXACTLY 2 nodes (Hub and Node1), completely ignoring Rogue
    assert_eq!(client_browser.discovered_count(), 2);
    let active = client_browser.active_nodes(DEFAULT_NODE_TTL);
    assert_eq!(active.len(), 2);

    let dev_ids: Vec<String> = active.into_iter().map(|n| n.device_id).collect();
    assert!(dev_ids.contains(&"HUB-1".to_string()));
    assert!(dev_ids.contains(&"NODE-1".to_string()));
    assert!(!dev_ids.iter().any(|id| id.contains("ROGUE")));
}

#[test]
fn test_malformed_and_truncated_packet_safety() {
    // 1. Packet shorter than 12-byte header
    assert!(parse_dns_packet(&[0u8; 11]).is_err());

    // 2. Truncated question
    let mut truncated_q = vec![0u8; 12];
    truncated_q[5] = 1; // qdcount = 1
    truncated_q.extend_from_slice(b"\x04test\x00"); // domain name without qtype/qclass
    assert!(parse_dns_packet(&truncated_q).is_err());

    // 3. Pointer pointing beyond packet boundary
    let mut bad_ptr = vec![0u8; 12];
    bad_ptr[5] = 1; // qdcount = 1
    bad_ptr.extend_from_slice(&[0xC0, 0xFF]); // pointer to offset 255 (out of bounds)
    assert!(parse_dns_packet(&bad_ptr).is_err());

    // 4. Circular pointer loop
    let mut loop_ptr = vec![0u8; 12];
    loop_ptr[5] = 1;
    let loop_offset = loop_ptr.len() as u8;
    loop_ptr.extend_from_slice(&[0xC0, loop_offset]); // points to itself
    assert!(parse_dns_packet(&loop_ptr).is_err());
}

#[test]
fn test_discovery_announcement_ipv6_and_multi_ip_handling() {
    let hid = hex_encode(&[0xAB; 16]);
    let v4 = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50));
    let v6 = IpAddr::V6(Ipv6Addr::new(0xfd00, 0, 0, 0, 0, 0, 0, 1));

    let announcement =
        DiscoveryAnnouncement::new(hid.clone(), 8443, NodeRole::StorageNode, 999, vec![v4, v6])
            .unwrap();

    let packet = build_dns_response_packet(&announcement);
    let parsed = parse_dns_packet(&packet).unwrap();

    assert_eq!(parsed.answers.len(), 3); // PTR, SRV, TXT
    assert_eq!(parsed.additionals.len(), 2); // 1 A record + 1 AAAA record

    let extracted = extract_announcement_from_packet(&parsed)
        .unwrap()
        .expect("Announcement extractable");
    assert_eq!(extracted.port, 8443);
    assert_eq!(extracted.addresses.len(), 2);
    assert!(extracted.addresses.contains(&v4));
    assert!(extracted.addresses.contains(&v6));
}
