//! AI resource governor and real-time playback preemption coordinator (`FR-ADV-002`, `NFR-RES-001`, `NFR-RES-003`).

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info, warn};

use crate::error::{AiError, Result};

/// Telemetry snapshot of AI resource governor state.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GovernorMetrics {
    /// Number of active concurrent playback streams on the host.
    pub active_playback_sessions: usize,
    /// Whether background AI inference is currently yielding to playback.
    pub is_yielding_to_playback: bool,
    /// Total number of background AI inferences preempted by playback events.
    pub total_preemptions: u64,
    /// Number of AI inference tasks currently executing.
    pub active_inference_tasks: usize,
    /// Hard memory cap in megabytes.
    pub memory_cap_mb: usize,
    /// Maximum worker threads allocated for AI tasks.
    pub worker_threads_cap: usize,
}

/// The resource governor coordinates AI process priority, memory bounds, and playback preemption.
#[derive(Debug, Clone)]
pub struct AiResourceGovernor {
    active_playback_count: Arc<AtomicUsize>,
    is_yielding: Arc<AtomicBool>,
    total_preemptions: Arc<AtomicU64>,
    active_inferences: Arc<AtomicUsize>,
    memory_cap_mb: usize,
    worker_threads_cap: usize,
    yield_to_playback_enabled: bool,
}

impl Default for AiResourceGovernor {
    fn default() -> Self {
        Self::new(1536, true)
    }
}

impl AiResourceGovernor {
    /// Constructs a new governor with specified memory ceiling and playback preemption flag.
    #[must_use]
    pub fn new(memory_cap_mb: usize, yield_to_playback: bool) -> Self {
        let logical_cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let max_threads = (logical_cores / 2).max(1);

        Self {
            active_playback_count: Arc::new(AtomicUsize::new(0)),
            is_yielding: Arc::new(AtomicBool::new(false)),
            total_preemptions: Arc::new(AtomicU64::new(0)),
            active_inferences: Arc::new(AtomicUsize::new(0)),
            memory_cap_mb: memory_cap_mb.min(1536), // Enforce 1.5 GB hard ceiling
            worker_threads_cap: max_threads,
            yield_to_playback_enabled: yield_to_playback,
        }
    }

    /// Signals that a real-time media playback or streaming session has started.
    pub fn notify_playback_start(&self) {
        let prev = self.active_playback_count.fetch_add(1, Ordering::SeqCst);
        self.is_yielding.store(true, Ordering::SeqCst);
        if prev == 0 {
            info!("Playback session started: AI Resource Governor actively PREEMPTING background AI inference");
        }
    }

    /// Signals that a real-time media playback or streaming session has ended.
    pub fn notify_playback_stop(&self) {
        let prev = self.active_playback_count.fetch_sub(1, Ordering::SeqCst);
        if prev <= 1 {
            self.active_playback_count.store(0, Ordering::SeqCst);
            self.is_yielding.store(false, Ordering::SeqCst);
            info!("All playback sessions idle: AI Resource Governor releasing preemption lock");
        }
    }

    /// Returns whether background AI tasks must yield immediately to real-time playback.
    #[must_use]
    pub fn should_yield(&self) -> bool {
        self.yield_to_playback_enabled && self.is_yielding.load(Ordering::SeqCst)
    }

    /// RAII guard representing an active AI inference task.
    ///
    /// # Errors
    /// Returns `AiError::PreemptedByPlayback` if active playback is currently running.
    pub fn acquire_inference_permit(&self) -> Result<InferencePermit> {
        if self.should_yield() {
            self.total_preemptions.fetch_add(1, Ordering::SeqCst);
            warn!("AI inference task rejected: Preempted by active media playback");
            return Err(AiError::PreemptedByPlayback);
        }

        self.active_inferences.fetch_add(1, Ordering::SeqCst);
        Ok(InferencePermit {
            active_inferences: Arc::clone(&self.active_inferences),
            is_yielding: Arc::clone(&self.is_yielding),
            yield_enabled: self.yield_to_playback_enabled,
        })
    }

    /// Returns current telemetry metrics.
    #[must_use]
    pub fn metrics(&self) -> GovernorMetrics {
        GovernorMetrics {
            active_playback_sessions: self.active_playback_count.load(Ordering::SeqCst),
            is_yielding_to_playback: self.is_yielding.load(Ordering::SeqCst),
            total_preemptions: self.total_preemptions.load(Ordering::SeqCst),
            active_inference_tasks: self.active_inferences.load(Ordering::SeqCst),
            memory_cap_mb: self.memory_cap_mb,
            worker_threads_cap: self.worker_threads_cap,
        }
    }
}

/// RAII execution permit tracking active inference lifecycle and yielding checks.
#[derive(Debug)]
pub struct InferencePermit {
    active_inferences: Arc<AtomicUsize>,
    is_yielding: Arc<AtomicBool>,
    yield_enabled: bool,
}

impl InferencePermit {
    /// Checkpoints during long-running inference (e.g. between audio chunks or video frames).
    ///
    /// # Errors
    /// Returns `AiError::PreemptedByPlayback` if playback has started since the task began.
    pub fn checkpoint(&self) -> Result<()> {
        if self.yield_enabled && self.is_yielding.load(Ordering::SeqCst) {
            debug!("Inference task preempted at checkpoint by newly started media playback");
            return Err(AiError::PreemptedByPlayback);
        }
        Ok(())
    }
}

impl Drop for InferencePermit {
    fn drop(&mut self) {
        self.active_inferences.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_governor_playback_preemption_lifecycle() {
        let governor = AiResourceGovernor::new(1536, true);
        assert!(!governor.should_yield());

        // 1. Acquire permit when idle succeeds
        let permit = governor
            .acquire_inference_permit()
            .expect("Permit acquired");
        assert_eq!(governor.metrics().active_inference_tasks, 1);
        assert!(permit.checkpoint().is_ok());

        // 2. Playback starts
        governor.notify_playback_start();
        assert!(governor.should_yield());

        // 3. Checkpoint during running task detects preemption
        let check_err = permit.checkpoint().unwrap_err();
        assert!(matches!(check_err, AiError::PreemptedByPlayback));

        // 4. Drop permit
        drop(permit);
        assert_eq!(governor.metrics().active_inference_tasks, 0);

        // 5. Subsequent inference attempts are immediately rejected
        let new_err = governor.acquire_inference_permit().unwrap_err();
        assert!(matches!(new_err, AiError::PreemptedByPlayback));
        assert_eq!(governor.metrics().total_preemptions, 1);

        // 6. Playback stops -> resume normal operations
        governor.notify_playback_stop();
        assert!(!governor.should_yield());
        let resume_permit = governor
            .acquire_inference_permit()
            .expect("Permit acquired after playback stopped");
        drop(resume_permit);
    }
}
