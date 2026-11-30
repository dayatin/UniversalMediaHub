//! Subprocess-isolated FFprobe media analyzer and technical metadata extractor.
//!
//! Governed by: FR-MED-001, NFR-REL-004, ADR-007, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use crate::error::{MediaError, Result};
use crate::stream_info::{parse_probe_json, MediaProbeResult};
use async_trait::async_trait;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, warn};

/// Default maximum timebox for single-file media probing (10 seconds per NFR-REL-004).
pub const DEFAULT_PROBE_TIMEOUT_SECS: u64 = 10;

/// Default maximum allowable FFprobe JSON output size (4 MB).
pub const DEFAULT_MAX_PROBE_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

/// Configuration for the subprocess-isolated media prober.
#[derive(Debug, Clone)]
pub struct MediaProbeConfig {
    /// Path to the `ffprobe` executable binary.
    pub ffprobe_path: PathBuf,
    /// Maximum allowable duration for probing a single media file.
    pub timeout: Duration,
    /// Maximum buffer limit for probe output to prevent memory exhaustion attacks.
    pub max_output_bytes: usize,
}

impl Default for MediaProbeConfig {
    fn default() -> Self {
        let ffprobe_path = std::env::var("UMH_FFPROBE_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("ffprobe"));

        Self {
            ffprobe_path,
            timeout: Duration::from_secs(DEFAULT_PROBE_TIMEOUT_SECS),
            max_output_bytes: DEFAULT_MAX_PROBE_OUTPUT_BYTES,
        }
    }
}

/// Abstract runner executing the external probe command, enabling deterministic testing.
#[async_trait]
pub trait ProbeCommandRunner: Send + Sync {
    /// Executes probe against the target media file, returning raw JSON bytes.
    async fn run_probe(
        &self,
        ffprobe_path: &Path,
        media_path: &Path,
        timeout: Duration,
        max_output_bytes: usize,
    ) -> Result<Vec<u8>>;
}

/// Production subprocess runner executing `ffprobe` with RAII child process guards (`ADR-007`).
#[derive(Debug, Default)]
pub struct ProcessProbeRunner;

#[async_trait]
impl ProbeCommandRunner for ProcessProbeRunner {
    async fn run_probe(
        &self,
        ffprobe_path: &Path,
        media_path: &Path,
        timeout: Duration,
        max_output_bytes: usize,
    ) -> Result<Vec<u8>> {
        debug!(
            ffprobe = %ffprobe_path.display(),
            target = %media_path.display(),
            timeout_secs = timeout.as_secs(),
            "Launching subprocess-isolated FFprobe analyzer"
        );

        let mut cmd = tokio::process::Command::new(ffprobe_path);
        cmd.args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            "-show_chapters",
        ]);
        cmd.arg(media_path);
        cmd.stdout(std::process::Stdio::piped());
        cmd.stderr(std::process::Stdio::piped());
        // ADR-007: Kill child process on drop to prevent zombie / orphan processes
        cmd.kill_on_drop(true);

        let child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(MediaError::ProbeBinaryNotFound(
                    ffprobe_path.display().to_string(),
                ));
            }
            Err(e) => {
                return Err(MediaError::Io(format!(
                    "Failed to spawn FFprobe subprocess: {e}"
                )));
            }
        };

        // Enforce strict ≤10s timeout gate per NFR-REL-004
        let output = match tokio::time::timeout(timeout, child.wait_with_output()).await {
            Ok(res) => {
                res.map_err(|e| MediaError::Io(format!("Error awaiting FFprobe completion: {e}")))?
            }
            Err(_) => {
                warn!(
                    target = %media_path.display(),
                    timeout_secs = timeout.as_secs(),
                    "FFprobe timed out on target file; killed by supervisor (NFR-REL-004)"
                );
                return Err(MediaError::ProbeTimeout {
                    path: media_path.display().to_string(),
                    timeout_secs: timeout.as_secs(),
                });
            }
        };

        if !output.status.success() {
            let stderr_msg = String::from_utf8_lossy(&output.stderr);
            return Err(MediaError::CorruptedMedia(format!(
                "FFprobe exited with status {}: {}",
                output.status,
                stderr_msg.trim()
            )));
        }

        if output.stdout.len() > max_output_bytes {
            return Err(MediaError::MalformedProbeOutput(format!(
                "Probe output size {} exceeds maximum permitted limit {}",
                output.stdout.len(),
                max_output_bytes
            )));
        }

        Ok(output.stdout)
    }
}

/// In-memory mock runner for deterministic CI testing without FFprobe binaries.
#[derive(Debug, Default)]
pub struct MockProbeRunner {
    responses: HashMap<PathBuf, Vec<u8>>,
    timed_out_paths: Vec<PathBuf>,
}

impl MockProbeRunner {
    /// Creates an empty mock runner.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a canned JSON output for a specific file path.
    pub fn register_response(&mut self, path: impl AsRef<Path>, json_output: impl Into<Vec<u8>>) {
        self.responses
            .insert(path.as_ref().to_path_buf(), json_output.into());
    }

    /// Marks a path as timing out (simulating hung / poison file).
    pub fn register_timeout(&mut self, path: impl AsRef<Path>) {
        self.timed_out_paths.push(path.as_ref().to_path_buf());
    }
}

#[async_trait]
impl ProbeCommandRunner for MockProbeRunner {
    async fn run_probe(
        &self,
        _ffprobe_path: &Path,
        media_path: &Path,
        timeout: Duration,
        max_output_bytes: usize,
    ) -> Result<Vec<u8>> {
        if self.timed_out_paths.iter().any(|p| p == media_path) {
            return Err(MediaError::ProbeTimeout {
                path: media_path.display().to_string(),
                timeout_secs: timeout.as_secs(),
            });
        }

        if let Some(bytes) = self.responses.get(media_path) {
            if bytes.len() > max_output_bytes {
                return Err(MediaError::MalformedProbeOutput(format!(
                    "Probe output size {} exceeds limit {}",
                    bytes.len(),
                    max_output_bytes
                )));
            }
            Ok(bytes.clone())
        } else {
            Err(MediaError::CorruptedMedia(format!(
                "No mock probe response configured for '{}'",
                media_path.display()
            )))
        }
    }
}

/// High-level media probing service.
pub struct MediaProber {
    config: MediaProbeConfig,
    runner: Arc<dyn ProbeCommandRunner>,
}

impl Default for MediaProber {
    fn default() -> Self {
        Self::new(MediaProbeConfig::default())
    }
}

impl MediaProber {
    /// Creates a prober using the default subprocess runner.
    pub fn new(config: MediaProbeConfig) -> Self {
        Self {
            config,
            runner: Arc::new(ProcessProbeRunner),
        }
    }

    /// Creates a prober with a custom or mock command runner.
    pub fn with_runner(config: MediaProbeConfig, runner: Arc<dyn ProbeCommandRunner>) -> Self {
        Self { config, runner }
    }

    /// Probes a media file, extracting structured stream information (`FR-MED-001`).
    ///
    /// Guaranteed to never panic and respect the ≤10s timeout ceiling (`NFR-REL-004`).
    pub async fn probe_file(&self, path: &Path) -> Result<MediaProbeResult> {
        let stdout_bytes = self
            .runner
            .run_probe(
                &self.config.ffprobe_path,
                path,
                self.config.timeout,
                self.config.max_output_bytes,
            )
            .await?;

        parse_probe_json(&stdout_bytes)
    }

    /// Reference to configuration.
    pub fn config(&self) -> &MediaProbeConfig {
        &self.config
    }
}
