//! Connection State Machine & Transport Telemetry.
//!
//! Enforces valid state transitions across connection lifecycles:
//! `Disconnected` -> `Connecting` -> `Handshaking` -> `Established` -> `Closing` -> `Closed`.

use crate::error::{NetworkError, Result};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Connection lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectionState {
    /// Socket is idle or uninitialized.
    Disconnected,
    /// Low-level TCP / transport connection in progress.
    Connecting,
    /// Low-level transport connected; executing cryptographic / protocol handshake.
    Handshaking,
    /// Connection verified, authenticated, and active for bidirectional data.
    Established,
    /// Graceful termination sequence initiated (FIN sent/received).
    Closing,
    /// Connection has cleanly terminated.
    Closed,
    /// Connection encountered an unrecoverable failure or timeout.
    Failed,
}

impl std::fmt::Display for ConnectionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disconnected => write!(f, "Disconnected"),
            Self::Connecting => write!(f, "Connecting"),
            Self::Handshaking => write!(f, "Handshaking"),
            Self::Established => write!(f, "Established"),
            Self::Closing => write!(f, "Closing"),
            Self::Closed => write!(f, "Closed"),
            Self::Failed => write!(f, "Failed"),
        }
    }
}

/// Validates whether a state transition is legal.
pub fn is_valid_transition(from: ConnectionState, to: ConnectionState) -> bool {
    use ConnectionState::*;
    match (from, to) {
        // Disconnected can begin connecting or be closed
        (Disconnected, Connecting | Closed) => true,
        // Connecting can progress to handshaking, established directly, or fail/abort
        (Connecting, Handshaking | Established | Failed | Disconnected | Closed) => true,
        // Handshaking can succeed to Established, or fail/abort
        (Handshaking, Established | Failed | Closing | Closed | Disconnected) => true,
        // Established can close gracefully, fail, or disconnect
        (Established, Closing | Failed | Closed | Disconnected) => true,
        // Closing can transition to Closed or Failed
        (Closing, Closed | Failed | Disconnected) => true,
        // Closed or Failed can re-attempt connecting or return to Disconnected
        (Closed | Failed, Connecting | Disconnected) => true,
        // Re-affirming the same state is a no-op
        (s1, s2) if s1 == s2 => true,
        _ => false,
    }
}

/// Tracks connection state, telemetry counters, and lifecycle timestamps.
#[derive(Debug)]
pub struct ConnectionTracker {
    state: ConnectionState,
    state_changed_at: Instant,
    connected_at: Option<Instant>,
    bytes_sent: u64,
    bytes_received: u64,
    frames_sent: u64,
    frames_received: u64,
}

impl Default for ConnectionTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl ConnectionTracker {
    /// Creates a new connection tracker in `Disconnected` state.
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            state: ConnectionState::Disconnected,
            state_changed_at: now,
            connected_at: None,
            bytes_sent: 0,
            bytes_received: 0,
            frames_sent: 0,
            frames_received: 0,
        }
    }

    /// Creates a new connection tracker pre-initialized in `Established` state.
    pub fn established() -> Self {
        let now = Instant::now();
        Self {
            state: ConnectionState::Established,
            state_changed_at: now,
            connected_at: Some(now),
            bytes_sent: 0,
            bytes_received: 0,
            frames_sent: 0,
            frames_received: 0,
        }
    }

    /// Current connection state.
    pub fn state(&self) -> ConnectionState {
        self.state
    }

    /// Transitions to a new connection state, enforcing the state machine invariants.
    pub fn transition_to(&mut self, next: ConnectionState) -> Result<()> {
        if !is_valid_transition(self.state, next) {
            return Err(NetworkError::InvalidStateTransition {
                from: self.state.to_string(),
                to: next.to_string(),
            });
        }

        let now = Instant::now();
        if next == ConnectionState::Established && self.connected_at.is_none() {
            self.connected_at = Some(now);
        } else if matches!(
            next,
            ConnectionState::Closed | ConnectionState::Failed | ConnectionState::Disconnected
        ) {
            self.connected_at = None;
        }

        self.state = next;
        self.state_changed_at = now;
        Ok(())
    }

    /// Records outbound traffic.
    pub fn record_sent(&mut self, bytes: usize) {
        self.bytes_sent = self.bytes_sent.saturating_add(bytes as u64);
        self.frames_sent = self.frames_sent.saturating_add(1);
    }

    /// Records inbound traffic.
    pub fn record_received(&mut self, bytes: usize) {
        self.bytes_received = self.bytes_received.saturating_add(bytes as u64);
        self.frames_received = self.frames_received.saturating_add(1);
    }

    /// Total bytes sent through this connection.
    pub fn bytes_sent(&self) -> u64 {
        self.bytes_sent
    }

    /// Total bytes received through this connection.
    pub fn bytes_received(&self) -> u64 {
        self.bytes_received
    }

    /// Total frames sent through this connection.
    pub fn frames_sent(&self) -> u64 {
        self.frames_sent
    }

    /// Total frames received through this connection.
    pub fn frames_received(&self) -> u64 {
        self.frames_received
    }

    /// Time spent in current state.
    pub fn time_in_current_state(&self) -> std::time::Duration {
        self.state_changed_at.elapsed()
    }

    /// Total connection uptime if in `Established` state.
    pub fn uptime(&self) -> Option<std::time::Duration> {
        self.connected_at.map(|t| t.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_state_transitions() {
        let mut tracker = ConnectionTracker::new();
        assert_eq!(tracker.state(), ConnectionState::Disconnected);

        tracker.transition_to(ConnectionState::Connecting).unwrap();
        assert_eq!(tracker.state(), ConnectionState::Connecting);

        tracker.transition_to(ConnectionState::Handshaking).unwrap();
        assert_eq!(tracker.state(), ConnectionState::Handshaking);

        tracker.transition_to(ConnectionState::Established).unwrap();
        assert_eq!(tracker.state(), ConnectionState::Established);
        assert!(tracker.uptime().is_some());

        tracker.transition_to(ConnectionState::Closing).unwrap();
        assert_eq!(tracker.state(), ConnectionState::Closing);

        tracker.transition_to(ConnectionState::Closed).unwrap();
        assert_eq!(tracker.state(), ConnectionState::Closed);
        assert!(tracker.uptime().is_none());
    }

    #[test]
    fn test_invalid_state_transition() {
        let mut tracker = ConnectionTracker::new();
        let err = tracker
            .transition_to(ConnectionState::Established)
            .unwrap_err();
        assert!(matches!(err, NetworkError::InvalidStateTransition { .. }));
    }

    #[test]
    fn test_telemetry_counters() {
        let mut tracker = ConnectionTracker::new();
        tracker.record_sent(1024);
        tracker.record_sent(512);
        tracker.record_received(2048);

        assert_eq!(tracker.bytes_sent(), 1536);
        assert_eq!(tracker.frames_sent(), 2);
        assert_eq!(tracker.bytes_received(), 2048);
        assert_eq!(tracker.frames_received(), 1);
    }
}
