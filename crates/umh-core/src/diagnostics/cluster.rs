//! Multi-node cluster health aggregator and topology visualizer.
//!
//! Governed by: FR-ADM-001, FR-NET-001, FR-NET-002, FR-HOST-002, ADR-001, ADR-004, UMH-ARCH-BASELINE-V1.0
//!
//! Collects distributed node telemetry across local LAN, direct WAN, encrypted overlay,
//! and blind relay links, constructing a real-time cluster topology map and detecting network partitions.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Functional operational role of an enrolled cluster node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeRole {
    /// Authoritative master node managing metadata, authentication, and transcoding.
    PrimaryHub,
    /// Dedicated storage host providing indexed disks or network shares.
    StorageNode,
    /// Read-only edge or satellite hub serving local clients.
    SatelliteHub,
    /// E2E encrypted zero-knowledge blind relay.
    BlindRelay,
}

/// Networking connectivity transport tier between cluster nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectionTier {
    /// Unrouted, high-speed local area network (< 5ms latency).
    LanDirect,
    /// Publicly routable WAN connection via UPnP/PCP or port-forwarding.
    DirectWan,
    /// P2P encrypted Noise_XX overlay tunnel.
    EncryptedOverlay,
    /// Blind encrypted relay intermediary.
    BlindRelay,
}

/// Operational health rating of a cluster node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeHealthState {
    /// Node is responsive, sending heartbeats within expected interval.
    Online,
    /// Node is reachable but exhibiting elevated latency or packet loss.
    Degraded,
    /// Node missed heartbeats and is currently unresponsive.
    Offline,
    /// Node is reachable from some peers but partitioned from the primary quorum.
    Partitioned,
}

/// Point-in-time state descriptor of an enrolled cluster node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusterNodeDescriptor {
    /// Unique 32-byte hex-encoded node device identifier.
    pub node_id: String,
    /// User-friendly label (e.g., "Living Room Primary", "Synology NAS").
    pub display_name: String,
    /// Node role within the distributed deployment.
    pub role: NodeRole,
    /// Ed25519 identity public key in hex format.
    pub public_key_hex: String,
    /// Known reachable IPv4/IPv6 addresses.
    pub ip_addresses: Vec<String>,
    /// Software build version running on the node.
    pub version: String,
    /// Epoch timestamp in milliseconds of the last received heartbeat.
    pub last_seen_epoch_ms: u64,
    /// Configured heartbeat reporting interval in milliseconds.
    pub heartbeat_interval_ms: u64,
    /// Evaluated operational health state.
    pub state: NodeHealthState,
    /// Number of active concurrent file transfer or streaming sessions.
    pub active_transfers: usize,
    /// Aggregate storage utilized on this node in bytes.
    pub storage_used_bytes: u64,
    /// Aggregate storage capacity on this node in bytes.
    pub storage_total_bytes: u64,
}

/// Network link between two cluster nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusterLink {
    /// Source node identifier.
    pub from_node_id: String,
    /// Target destination node identifier.
    pub to_node_id: String,
    /// Transport tier utilized for this connection link.
    pub tier: ConnectionTier,
    /// Measured round-trip latency in milliseconds.
    pub latency_ms: f32,
    /// Latency jitter standard deviation in milliseconds.
    pub jitter_ms: f32,
    /// Measured packet loss percentage (0.0 to 100.0).
    pub packet_loss_pct: f32,
    /// Estimated available bandwidth in megabits per second.
    pub bandwidth_estimate_mbps: f32,
    /// Whether link traffic is cryptographically encrypted.
    pub is_encrypted: bool,
}

/// Consolidated cluster topology map and health diagnostic assessment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusterTopologyMap {
    /// Generation timestamp in epoch milliseconds.
    pub generated_at_ms: u64,
    /// Node ID of the observing hub.
    pub local_node_id: String,
    /// All registered cluster nodes and their evaluated statuses.
    pub nodes: Vec<ClusterNodeDescriptor>,
    /// Active network connectivity links.
    pub links: Vec<ClusterLink>,
    /// Mesh connectivity density score (0.0 = completely isolated, 1.0 = fully connected clique).
    pub mesh_density_score: f32,
    /// Groupings of mutually connected node IDs (detects isolated or partitioned subgraphs).
    pub partition_groups: Vec<Vec<String>>,
    /// Average cluster-wide network latency in milliseconds.
    pub average_latency_ms: f32,
    /// High-level diagnostic summary of the cluster.
    pub health_summary: String,
}

/// Multi-node cluster health aggregator tracking node statuses and mesh topology.
#[derive(Debug, Clone)]
pub struct ClusterHealthAggregator {
    local_node_id: String,
    nodes: HashMap<String, ClusterNodeDescriptor>,
    links: Vec<ClusterLink>,
}

impl ClusterHealthAggregator {
    /// Creates a new cluster health aggregator bound to the local node identifier.
    #[must_use]
    pub fn new(local_node_id: String) -> Self {
        Self {
            local_node_id,
            nodes: HashMap::new(),
            links: Vec::new(),
        }
    }

    /// Returns the local node identifier.
    #[must_use]
    pub fn local_node_id(&self) -> &str {
        &self.local_node_id
    }

    /// Registers or updates the descriptor for a cluster node.
    pub fn register_or_update_node(&mut self, node: ClusterNodeDescriptor) {
        self.nodes.insert(node.node_id.clone(), node);
    }

    /// Removes an enrolled node from the cluster registry.
    pub fn remove_node(&mut self, node_id: &str) {
        self.nodes.remove(node_id);
        self.links
            .retain(|link| link.from_node_id != node_id && link.to_node_id != node_id);
    }

    /// Records or updates an active network link between two nodes.
    pub fn record_link(&mut self, link: ClusterLink) {
        self.links.retain(|existing| {
            !(existing.from_node_id == link.from_node_id && existing.to_node_id == link.to_node_id)
        });
        self.links.push(link);
    }

    /// Evaluates current cluster health, detects partitions, and produces a topology map.
    #[must_use]
    pub fn evaluate_cluster_health(&self, current_time_ms: u64) -> ClusterTopologyMap {
        let mut evaluated_nodes = Vec::with_capacity(self.nodes.len());
        let mut online_count = 0;
        let mut degraded_count = 0;
        let mut offline_count = 0;

        // 1. Evaluate individual node health based on heartbeat recency
        for node in self.nodes.values() {
            let mut evaluated = node.clone();
            let elapsed_ms = current_time_ms.saturating_sub(node.last_seen_epoch_ms);
            let heartbeat_threshold_ms = node.heartbeat_interval_ms.max(5000);

            if elapsed_ms > heartbeat_threshold_ms * 3 {
                evaluated.state = NodeHealthState::Offline;
                offline_count += 1;
            } else if elapsed_ms > heartbeat_threshold_ms * 2 {
                evaluated.state = NodeHealthState::Degraded;
                degraded_count += 1;
            } else {
                evaluated.state = NodeHealthState::Online;
                online_count += 1;
            }
            evaluated_nodes.push(evaluated);
        }

        // Sort nodes by ID for deterministic topology presentation
        evaluated_nodes.sort_by(|a, b| a.node_id.cmp(&b.node_id));

        // 2. Compute mesh connectivity density score
        let node_count = evaluated_nodes.len();
        let possible_links = if node_count > 1 {
            node_count * (node_count - 1)
        } else {
            1
        };
        let active_links_count = self.links.len();
        let mesh_density_score = if node_count <= 1 {
            1.0
        } else {
            (active_links_count as f32 / possible_links as f32).clamp(0.0, 1.0)
        };

        // 3. Compute average latency across active links
        let average_latency_ms = if self.links.is_empty() {
            0.0
        } else {
            let total_latency: f32 = self.links.iter().map(|l| l.latency_ms).sum();
            total_latency / self.links.len() as f32
        };

        // 4. Partition detection via connected components algorithm
        let mut adj: HashMap<&str, HashSet<&str>> = HashMap::new();
        for node in &evaluated_nodes {
            adj.entry(&node.node_id).or_default();
        }
        for link in &self.links {
            adj.entry(&link.from_node_id)
                .or_default()
                .insert(&link.to_node_id);
            adj.entry(&link.to_node_id)
                .or_default()
                .insert(&link.from_node_id);
        }

        let mut visited: HashSet<&str> = HashSet::new();
        let mut partition_groups = Vec::new();

        for node in &evaluated_nodes {
            if !visited.contains(node.node_id.as_str()) {
                let mut component = Vec::new();
                let mut queue = vec![node.node_id.as_str()];
                visited.insert(node.node_id.as_str());

                while let Some(curr) = queue.pop() {
                    component.push(curr.to_string());
                    if let Some(neighbors) = adj.get(curr) {
                        for &next in neighbors {
                            if visited.insert(next) {
                                queue.push(next);
                            }
                        }
                    }
                }
                component.sort();
                partition_groups.push(component);
            }
        }

        // 5. Build summary narrative
        let is_partitioned = partition_groups.len() > 1 && node_count > 1;
        let health_summary = format!(
            "Cluster topology evaluated: {} total nodes ({} online, {} degraded, {} offline). {} links active. Avg latency: {:.1}ms. Partitioned: {}.",
            node_count,
            online_count,
            degraded_count,
            offline_count,
            self.links.len(),
            average_latency_ms,
            if is_partitioned { "YES (split-brain risk)" } else { "NO (single partition)" }
        );

        ClusterTopologyMap {
            generated_at_ms: current_time_ms,
            local_node_id: self.local_node_id.clone(),
            nodes: evaluated_nodes,
            links: self.links.clone(),
            mesh_density_score,
            partition_groups,
            average_latency_ms,
            health_summary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cluster_topology_single_node() {
        let mut agg = ClusterHealthAggregator::new("node_local".to_string());
        let now_ms = 1700000000000;

        agg.register_or_update_node(ClusterNodeDescriptor {
            node_id: "node_local".to_string(),
            display_name: "Local Hub".to_string(),
            role: NodeRole::PrimaryHub,
            public_key_hex: "aabbcc".to_string(),
            ip_addresses: vec!["127.0.0.1".to_string()],
            version: "0.1.0".to_string(),
            last_seen_epoch_ms: now_ms,
            heartbeat_interval_ms: 5000,
            state: NodeHealthState::Online,
            active_transfers: 0,
            storage_used_bytes: 1000,
            storage_total_bytes: 5000,
        });

        let map = agg.evaluate_cluster_health(now_ms);
        assert_eq!(map.nodes.len(), 1);
        assert_eq!(map.nodes[0].state, NodeHealthState::Online);
        assert_eq!(map.mesh_density_score, 1.0);
        assert_eq!(map.partition_groups.len(), 1);
    }

    #[test]
    fn test_cluster_multi_node_partition_detection() {
        let mut agg = ClusterHealthAggregator::new("hub_primary".to_string());
        let now_ms = 1700000000000;

        // Node 1: Primary Hub
        agg.register_or_update_node(ClusterNodeDescriptor {
            node_id: "hub_primary".to_string(),
            display_name: "Primary".to_string(),
            role: NodeRole::PrimaryHub,
            public_key_hex: "11".to_string(),
            ip_addresses: vec!["192.168.1.10".to_string()],
            version: "0.1.0".to_string(),
            last_seen_epoch_ms: now_ms,
            heartbeat_interval_ms: 5000,
            state: NodeHealthState::Online,
            active_transfers: 1,
            storage_used_bytes: 10_000,
            storage_total_bytes: 50_000,
        });

        // Node 2: Storage Node (Connected to primary)
        agg.register_or_update_node(ClusterNodeDescriptor {
            node_id: "storage_nas".to_string(),
            display_name: "NAS".to_string(),
            role: NodeRole::StorageNode,
            public_key_hex: "22".to_string(),
            ip_addresses: vec!["192.168.1.50".to_string()],
            version: "0.1.0".to_string(),
            last_seen_epoch_ms: now_ms - 2000,
            heartbeat_interval_ms: 5000,
            state: NodeHealthState::Online,
            active_transfers: 0,
            storage_used_bytes: 50_000,
            storage_total_bytes: 100_000,
        });

        // Node 3: Isolated Satellite Node (Partitioned)
        agg.register_or_update_node(ClusterNodeDescriptor {
            node_id: "satellite_remote".to_string(),
            display_name: "Satellite".to_string(),
            role: NodeRole::SatelliteHub,
            public_key_hex: "33".to_string(),
            ip_addresses: vec!["10.0.0.1".to_string()],
            version: "0.1.0".to_string(),
            last_seen_epoch_ms: now_ms - 1000,
            heartbeat_interval_ms: 5000,
            state: NodeHealthState::Online,
            active_transfers: 0,
            storage_used_bytes: 5_000,
            storage_total_bytes: 20_000,
        });

        // Link between Primary and NAS only
        agg.record_link(ClusterLink {
            from_node_id: "hub_primary".to_string(),
            to_node_id: "storage_nas".to_string(),
            tier: ConnectionTier::LanDirect,
            latency_ms: 1.5,
            jitter_ms: 0.2,
            packet_loss_pct: 0.0,
            bandwidth_estimate_mbps: 1000.0,
            is_encrypted: true,
        });

        let map = agg.evaluate_cluster_health(now_ms);
        assert_eq!(map.nodes.len(), 3);
        assert_eq!(map.links.len(), 1);
        assert_eq!(map.average_latency_ms, 1.5);
        // There should be 2 partition groups: ["hub_primary", "storage_nas"] and ["satellite_remote"]
        assert_eq!(map.partition_groups.len(), 2);
        assert!(map.health_summary.contains("Partitioned: YES"));
    }
}
