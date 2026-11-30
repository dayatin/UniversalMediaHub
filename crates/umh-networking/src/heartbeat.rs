//! Keep-Alive Heartbeat Supervisor (`FR-NET-006`, `NFR-REL-003`).
//!
//! Enforces active connection health monitoring with a 1.0s ping interval and
//! 2.0s stall detection threshold to power sub-5s roaming failover.

use std::time::{Duration, Instant};

/// Configuration for connection heartbeat supervision.
#[derive(Debug, Clone, Copy)]
pub struct HeartbeatConfig {
    /// Interval between successive ping frames (default: 1.0s).
    pub ping_interval: Duration,
    /// Maximum allowable elapsed time without activity before connection is marked stalled (default: 2.0s).
    pub timeout: Duration,
    /// Maximum count of unacknowledged pings before marking stalled (default: 2).
    pub max_missed_pings: u32,
}

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            ping_interval: Duration::from_millis(1000), // 1.0s cadence (NFR-REL-003)
            timeout: Duration::from_millis(2000),       // 2.0s timeout detection (NFR-REL-003)
            max_missed_pings: 2,
        }
    }
}

/// Active heartbeat supervisor tracking pings, pongs, round-trip time, and stall conditions.
#[derive(Debug)]
pub struct HeartbeatSupervisor {
    config: HeartbeatConfig,
    last_ping_sent_at: Option<Instant>,
    last_pong_received_at: Option<Instant>,
    last_activity_at: Instant,
    last_ping_seq: u64,
    unacked_pings: u32,
    latest_rtt: Option<Duration>,
}

impl Default for HeartbeatSupervisor {
    fn default() -> Self {
        Self::new(HeartbeatConfig::default())
    }
}

impl HeartbeatSupervisor {
    /// Creates a new heartbeat supervisor with specified configuration.
    pub fn new(config: HeartbeatConfig) -> Self {
        let now = Instant::now();
        Self {
            config,
            last_ping_sent_at: None,
            last_pong_received_at: None,
            last_activity_at: now,
            last_ping_seq: 0,
            unacked_pings: 0,
            latest_rtt: None,
        }
    }

    /// Evaluates whether a ping frame should be dispatched.
    pub fn should_send_ping(&self) -> bool {
        match self.last_ping_sent_at {
            None => true,
            Some(t) => t.elapsed() >= self.config.ping_interval,
        }
    }

    /// Records that a ping frame was dispatched.
    pub fn record_ping_sent(&mut self, seq: u64) {
        self.last_ping_sent_at = Some(Instant::now());
        self.last_ping_seq = seq;
        self.unacked_pings = self.unacked_pings.saturating_add(1);
    }

    /// Records that a pong frame was received in response to a ping.
    pub fn record_pong_received(&mut self, seq: u64) {
        let now = Instant::now();
        if seq == self.last_ping_seq {
            if let Some(sent) = self.last_ping_sent_at {
                self.latest_rtt = Some(now.duration_since(sent));
            }
        }
        self.last_pong_received_at = Some(now);
        self.last_activity_at = now;
        self.unacked_pings = 0;
    }

    /// Records that any valid inbound traffic frame was received from peer.
    pub fn record_activity(&mut self) {
        self.last_activity_at = Instant::now();
        // Receiving any frame confirms peer responsiveness
        self.unacked_pings = 0;
    }

    /// Checks whether the connection is stalled (missed pings or exceeded timeout threshold).
    pub fn is_stalled(&self) -> bool {
        let elapsed = self.last_activity_at.elapsed();
        if elapsed >= self.config.timeout {
            return true;
        }
        if self.unacked_pings >= self.config.max_missed_pings {
            if let Some(sent) = self.last_ping_sent_at {
                if sent.elapsed() >= self.config.ping_interval {
                    return true;
                }
            }
        }
        false
    }

    /// Duration until the next ping should be transmitted.
    pub fn time_until_next_ping(&self) -> Duration {
        match self.last_ping_sent_at {
            None => Duration::ZERO,
            Some(t) => {
                let elapsed = t.elapsed();
                if elapsed >= self.config.ping_interval {
                    Duration::ZERO
                } else {
                    self.config.ping_interval - elapsed
                }
            }
        }
    }

    /// Most recent observed round-trip latency.
    pub fn latest_rtt(&self) -> Option<Duration> {
        self.latest_rtt
    }

    /// Resets the supervisor state (e.g. after connection re-establishment).
    pub fn reset(&mut self) {
        let now = Instant::now();
        self.last_ping_sent_at = None;
        self.last_pong_received_at = None;
        self.last_activity_at = now;
        self.last_ping_seq = 0;
        self.unacked_pings = 0;
    }

    /// Returns the active configuration.
    pub fn config(&self) -> &HeartbeatConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heartbeat_initial_state() {
        let supervisor = HeartbeatSupervisor::default();
        assert!(supervisor.should_send_ping());
        assert!(!supervisor.is_stalled());
        assert_eq!(supervisor.latest_rtt(), None);
    }

    #[test]
    fn test_heartbeat_ping_pong_rtt() {
        let mut supervisor = HeartbeatSupervisor::default();
        supervisor.record_ping_sent(1);
        assert!(!supervisor.should_send_ping());

        supervisor.record_pong_received(1);
        assert!(supervisor.latest_rtt().is_some());
        assert!(!supervisor.is_stalled());
    }

    #[test]
    fn test_heartbeat_stall_detection() {
        let config = HeartbeatConfig {
            ping_interval: Duration::from_millis(10),
            timeout: Duration::from_millis(20),
            max_missed_pings: 2,
        };
        let mut supervisor = HeartbeatSupervisor::new(config);
        supervisor.record_ping_sent(1);
        supervisor.record_ping_sent(2);

        std::thread::sleep(Duration::from_millis(25));
        assert!(supervisor.is_stalled());
    }

    #[test]
    fn test_activity_clears_stall() {
        let config = HeartbeatConfig {
            ping_interval: Duration::from_millis(10),
            timeout: Duration::from_millis(30),
            max_missed_pings: 2,
        };
        let mut supervisor = HeartbeatSupervisor::new(config);
        supervisor.record_ping_sent(1);

        // Before timeout, record activity
        std::thread::sleep(Duration::from_millis(15));
        supervisor.record_activity();
        assert!(!supervisor.is_stalled());
    }
}
