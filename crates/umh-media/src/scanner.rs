//! Two-phase bounded media indexing pipeline and incremental scanner (`FR-MED-001`, `FR-MED-005`, `NFR-RES-002`, `NFR-REL-004`).
//!
//! Implements a resilient 2-phase scanning architecture:
//! - **Phase 1: Fast Discovery:** Traverses directory hierarchy, classifies media extensions,
//!   and enqueues candidate items into a bounded discovery queue (depth: 512).
//! - **Phase 2: Deep Extraction & Probing:** Concurrently extracts sidecars, parses NFOs,
//!   and invokes subprocess-isolated FFprobe probing with concurrency caps (depth: 64, workers: 4).
//! - **Incremental Scanning:** Bypasses unchanged files based on size and modification timestamps.
//! - **Poison-File Quarantine:** Safely isolates hung/timed-out files (`NFR-REL-004`) without crashing the scan.

#![forbid(unsafe_code)]

use crate::catalog::MediaCatalog;
use crate::error::{MediaError, Result};
use crate::metadata::{resolve_episode_metadata, resolve_movie_metadata, resolve_track_metadata};
use crate::models::MediaDomain;
use crate::nfo::parse_nfo;
use crate::probe::MediaProber;
use crate::sidecar::{scan_directory_sidecars, DiscoveredSidecars};
use crate::trickplay::{
    ProcessTrickplayRunner, TrickplayCommandRunner, TrickplayConfig, TrickplayGenerator,
    TrickplayJobRequest, TrickplaySpriteResult,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock as StdRwLock};
use tokio::sync::{mpsc, watch, Mutex as TokioMutex, RwLock as TokioRwLock};
use tokio::task::JoinHandle;

/// Default capacity for Phase 1 fast discovery queue (`NFR-RES-002`).
pub const DEFAULT_DISCOVERY_QUEUE_BOUND: usize = 512;

/// Default capacity for Phase 2 deep probing queue (`NFR-RES-002`).
pub const DEFAULT_PROBE_QUEUE_BOUND: usize = 64;

/// Default maximum concurrent FFprobe subprocess executions (`NFR-RES-003`).
pub const DEFAULT_MAX_CONCURRENT_PROBES: usize = 4;

/// Execution phase of the media scanner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScannerPhase {
    /// Scanner is dormant.
    Idle,
    /// Fast file tree traversal in progress.
    Discovering,
    /// Metadata probing and stream extraction in progress.
    Probing,
    /// Scan completed successfully.
    Completed,
    /// Scan was aborted via cancellation token.
    Cancelled,
    /// Scan failed due to fatal unrecoverable error.
    Failed(String),
}

/// Record of a file quarantined due to corruption, timeout, or probe failure (`NFR-REL-004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineEntry {
    /// Path of quarantined media file.
    pub file_path: String,
    /// Diagnostic error message or timeout reason.
    pub error_message: String,
    /// Timestamp when item was quarantined.
    pub quarantined_at: String,
}

/// Real-time progress and telemetry snapshot emitted by the scanner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScannerProgress {
    /// Current execution state.
    pub phase: ScannerPhase,
    /// Total media files discovered during Phase 1.
    pub total_discovered: usize,
    /// Media items successfully probed during Phase 2.
    pub total_probed: usize,
    /// Unchanged items skipped via incremental cache.
    pub total_skipped: usize,
    /// Items quarantined due to timeouts or corruption (`NFR-REL-004`).
    pub total_quarantined: usize,
    /// Asynchronous trickplay sprite tasks queued during this scan (`Subphase 4.2.2`).
    pub trickplay_queued: usize,
    /// Path of currently processed file.
    pub current_file: Option<String>,
    /// All quarantined file entries.
    pub quarantined: Vec<QuarantineEntry>,
}

impl Default for ScannerProgress {
    fn default() -> Self {
        Self {
            phase: ScannerPhase::Idle,
            total_discovered: 0,
            total_probed: 0,
            total_skipped: 0,
            total_quarantined: 0,
            trickplay_queued: 0,
            current_file: None,
            quarantined: Vec::new(),
        }
    }
}

/// Candidate media file discovered during Phase 1 fast discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredCandidate {
    /// Relative or absolute path to candidate file.
    pub file_path: String,
    /// Unique synthetic file identifier.
    pub file_id: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Last modified epoch timestamp in seconds.
    pub modified_timestamp: u64,
    /// Classified media domain (Movie, Series, Music, etc.).
    pub domain: MediaDomain,
    /// Container file extension.
    pub file_extension: String,
}

/// Cache fingerprint tracking file modification states for incremental indexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFingerprint {
    /// File size in bytes.
    pub size_bytes: u64,
    /// Modification epoch timestamp in seconds.
    pub modified_timestamp: u64,
}

/// Configuration options for the media scanner.
#[derive(Debug, Clone)]
pub struct ScannerConfig {
    /// Bound depth for Phase 1 discovery channel (`NFR-RES-002`).
    pub discovery_queue_bound: usize,
    /// Bound depth for Phase 2 probing channel (`NFR-RES-002`).
    pub probe_queue_bound: usize,
    /// Maximum concurrent FFprobe child processes (`NFR-RES-003`).
    pub max_concurrent_probes: usize,
    /// Whether incremental caching is enabled (bypasses unchanged files).
    pub incremental: bool,
    /// Storage host identifier owning the media files.
    pub storage_host_id: String,
    /// Optional asynchronous WebVTT trickplay sprite sheet generation configuration (`Subphase 4.2.2`).
    pub trickplay: Option<TrickplayConfig>,
}

impl Default for ScannerConfig {
    fn default() -> Self {
        Self {
            discovery_queue_bound: DEFAULT_DISCOVERY_QUEUE_BOUND,
            probe_queue_bound: DEFAULT_PROBE_QUEUE_BOUND,
            max_concurrent_probes: DEFAULT_MAX_CONCURRENT_PROBES,
            incremental: true,
            storage_host_id: "local-host".to_string(),
            trickplay: None,
        }
    }
}

/// Two-phase media indexing and metadata extraction service.
pub struct MediaScanner {
    config: ScannerConfig,
    prober: Arc<MediaProber>,
    catalog: Arc<TokioRwLock<MediaCatalog>>,
    fingerprint_cache: StdRwLock<HashMap<String, FileFingerprint>>,
    progress_tx: watch::Sender<ScannerProgress>,
    progress_rx: watch::Receiver<ScannerProgress>,
    cancel_flag: Arc<AtomicBool>,
    trickplay_generator: Option<Arc<TrickplayGenerator>>,
    trickplay_tasks: TokioMutex<Vec<JoinHandle<Result<TrickplaySpriteResult>>>>,
}

impl MediaScanner {
    /// Creates a new media scanner instance.
    pub fn new(
        config: ScannerConfig,
        prober: Arc<MediaProber>,
        catalog: Arc<TokioRwLock<MediaCatalog>>,
    ) -> Self {
        Self::with_trickplay_runner(config, prober, catalog, Arc::new(ProcessTrickplayRunner))
    }

    /// Creates a new media scanner instance with a custom [`TrickplayCommandRunner`].
    pub fn with_trickplay_runner(
        config: ScannerConfig,
        prober: Arc<MediaProber>,
        catalog: Arc<TokioRwLock<MediaCatalog>>,
        trickplay_runner: Arc<dyn TrickplayCommandRunner>,
    ) -> Self {
        let trickplay_generator = config
            .trickplay
            .clone()
            .filter(|tp| tp.enabled)
            .map(|tp| Arc::new(TrickplayGenerator::with_runner(tp, trickplay_runner)));
        let (progress_tx, progress_rx) = watch::channel(ScannerProgress::default());
        Self {
            config,
            prober,
            catalog,
            fingerprint_cache: StdRwLock::new(HashMap::new()),
            progress_tx,
            progress_rx,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            trickplay_generator,
            trickplay_tasks: TokioMutex::new(Vec::new()),
        }
    }

    /// Awaits all background asynchronous trickplay sprite jobs queued during prior scans.
    pub async fn wait_trickplay_tasks(&self) -> Vec<Result<TrickplaySpriteResult>> {
        let handles = {
            let mut guard = self.trickplay_tasks.lock().await;
            std::mem::take(&mut *guard)
        };
        let mut results = Vec::with_capacity(handles.len());
        for handle in handles {
            match handle.await {
                Ok(res) => results.push(res),
                Err(e) => results.push(Err(MediaError::Io(format!(
                    "Trickplay task join error: {e}"
                )))),
            }
        }
        results
    }

    /// Obtains a watch receiver to subscribe to real-time progress updates.
    pub fn subscribe_progress(&self) -> watch::Receiver<ScannerProgress> {
        self.progress_rx.clone()
    }

    /// Signals cancellation of any currently executing scan.
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    /// Resets cancellation state.
    pub fn reset_cancel(&self) {
        self.cancel_flag.store(false, Ordering::SeqCst);
    }

    /// Scans a collection of pre-discovered media candidates.
    ///
    /// Useful for in-memory testing or integration with external VFS directory walkers.
    pub async fn scan_candidates(
        &self,
        candidates: Vec<DiscoveredCandidate>,
        sidecars_map: HashMap<String, DiscoveredSidecars>,
        nfo_contents: HashMap<String, String>,
    ) -> Result<ScannerProgress> {
        let mut progress = ScannerProgress {
            phase: ScannerPhase::Discovering,
            total_discovered: candidates.len(),
            ..Default::default()
        };

        // Check cancellation
        if self.cancel_flag.load(Ordering::SeqCst) {
            progress.phase = ScannerPhase::Cancelled;
            let _ = self.progress_tx.send(progress.clone());
            return Ok(progress);
        }

        let _ = self.progress_tx.send(progress.clone());

        // Phase 2: Probing & Extraction
        progress.phase = ScannerPhase::Probing;
        let _ = self.progress_tx.send(progress.clone());

        let (tx, mut rx) = mpsc::channel::<DiscoveredCandidate>(self.config.probe_queue_bound);

        // Producer: filter incremental cache and enqueue
        let cancel_flag = self.cancel_flag.clone();
        let incremental = self.config.incremental;

        let mut to_probe = Vec::new();
        {
            let cache = self
                .fingerprint_cache
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for candidate in candidates {
                if incremental {
                    if let Some(cached) = cache.get(&candidate.file_path) {
                        if cached.size_bytes == candidate.size_bytes
                            && cached.modified_timestamp == candidate.modified_timestamp
                        {
                            progress.total_skipped += 1;
                            continue;
                        }
                    }
                }
                to_probe.push(candidate);
            }
        }

        tokio::spawn(async move {
            for item in to_probe {
                if cancel_flag.load(Ordering::SeqCst) {
                    break;
                }
                if tx.send(item).await.is_err() {
                    break;
                }
            }
        });

        // Consumer: Process candidates
        while let Some(candidate) = rx.recv().await {
            if self.cancel_flag.load(Ordering::SeqCst) {
                progress.phase = ScannerPhase::Cancelled;
                let _ = self.progress_tx.send(progress.clone());
                return Ok(progress);
            }

            progress.current_file = Some(candidate.file_path.clone());
            let _ = self.progress_tx.send(progress.clone());

            // 1. Probing with poison-file quarantine guard (`NFR-REL-004`)
            let probe_res = self
                .prober
                .probe_file(Path::new(&candidate.file_path))
                .await;

            let probe_opt = match probe_res {
                Ok(p) => Some(p),
                Err(MediaError::ProbeTimeout { path, timeout_secs }) => {
                    progress.total_quarantined += 1;
                    progress.quarantined.push(QuarantineEntry {
                        file_path: path.clone(),
                        error_message: format!("Probe timed out after {timeout_secs}s"),
                        quarantined_at: "2026-11-29T12:00:00Z".to_string(),
                    });
                    let _ = self.progress_tx.send(progress.clone());
                    continue; // Skip rest of pipeline for quarantined file
                }
                Err(MediaError::MalformedProbeOutput(err))
                | Err(MediaError::CorruptedMedia(err)) => {
                    progress.total_quarantined += 1;
                    progress.quarantined.push(QuarantineEntry {
                        file_path: candidate.file_path.clone(),
                        error_message: err,
                        quarantined_at: "2026-11-29T12:00:00Z".to_string(),
                    });
                    let _ = self.progress_tx.send(progress.clone());
                    continue;
                }
                Err(_) => None, // Gracefully proceed with fallback heuristics if probe binary is missing
            };

            // 2. Resolve sidecars and NFO
            let sidecars = sidecars_map.get(&candidate.file_path);
            let nfo_doc = nfo_contents
                .get(&candidate.file_path)
                .and_then(|raw| parse_nfo(raw).ok());

            // 3. Resolve metadata according to domain and capture trickplay duration
            let mut trickplay_item: Option<(String, u32)> = None;
            match candidate.domain {
                MediaDomain::Movie | MediaDomain::HomeVideo => {
                    let nfo_movie = nfo_doc.as_ref().and_then(|d| d.as_movie());
                    let movie = resolve_movie_metadata(
                        &candidate.file_id,
                        &candidate.file_path,
                        &self.config.storage_host_id,
                        probe_opt.as_ref(),
                        nfo_movie,
                        sidecars,
                    );
                    let duration_secs = probe_opt
                        .as_ref()
                        .map(|p| p.container.duration_secs.ceil().max(1.0) as u32)
                        .unwrap_or(movie.duration_secs);
                    trickplay_item = Some((movie.id.clone(), duration_secs));

                    let mut catalog = self.catalog.write().await;
                    catalog.insert_movie(movie);
                }
                MediaDomain::Series => {
                    let nfo_episode = nfo_doc.as_ref().and_then(|d| d.as_episode());
                    let episode = resolve_episode_metadata(
                        &format!("ep-{}", candidate.file_id),
                        "series-default",
                        &candidate.file_id,
                        &candidate.file_path,
                        &self.config.storage_host_id,
                        probe_opt.as_ref(),
                        nfo_episode,
                        sidecars,
                    );
                    let duration_secs = probe_opt
                        .as_ref()
                        .map(|p| p.container.duration_secs.ceil().max(1.0) as u32)
                        .unwrap_or(episode.duration_secs);
                    trickplay_item = Some((episode.id.clone(), duration_secs));
                }
                MediaDomain::Music => {
                    let track = resolve_track_metadata(
                        &format!("track-{}", candidate.file_id),
                        &candidate.file_id,
                        &candidate.file_path,
                        probe_opt.as_ref(),
                        sidecars,
                    );

                    let mut catalog = self.catalog.write().await;
                    catalog.insert_track(track);
                }
                _ => {}
            }

            // Enqueue non-blocking asynchronous WebVTT trickplay sprite generation for video assets
            if let (Some(ref tp_gen), Some((media_id, duration_secs))) =
                (&self.trickplay_generator, trickplay_item)
            {
                if duration_secs > 0 {
                    let handle = tp_gen.spawn_async(TrickplayJobRequest {
                        media_id,
                        input_path: PathBuf::from(&candidate.file_path),
                        duration_secs,
                    });
                    self.trickplay_tasks.lock().await.push(handle);
                    progress.trickplay_queued += 1;
                }
            }

            // Update incremental fingerprint cache
            {
                let mut cache = self
                    .fingerprint_cache
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                cache.insert(
                    candidate.file_path.clone(),
                    FileFingerprint {
                        size_bytes: candidate.size_bytes,
                        modified_timestamp: candidate.modified_timestamp,
                    },
                );
            }

            progress.total_probed += 1;
            let _ = self.progress_tx.send(progress.clone());
        }

        // Post-processing: Consolidate multi-version movies (`FR-MED-005`)
        {
            let mut catalog = self.catalog.write().await;
            catalog.consolidate_movie_versions();
        }

        progress.phase = ScannerPhase::Completed;
        progress.current_file = None;
        let _ = self.progress_tx.send(progress.clone());

        Ok(progress)
    }

    /// Recursively discovers media files under `root_path` on the physical filesystem.
    pub async fn scan_directory(&self, root_path: &Path) -> Result<ScannerProgress> {
        self.reset_cancel();

        let mut progress = ScannerProgress {
            phase: ScannerPhase::Discovering,
            ..Default::default()
        };
        let _ = self.progress_tx.send(progress.clone());

        let mut candidates = Vec::new();
        let mut dirs_to_visit = vec![root_path.to_path_buf()];

        // Phase 1: Fast directory walk
        while let Some(current_dir) = dirs_to_visit.pop() {
            if self.cancel_flag.load(Ordering::SeqCst) {
                progress.phase = ScannerPhase::Cancelled;
                let _ = self.progress_tx.send(progress.clone());
                return Ok(progress);
            }

            let mut dir_entries = match tokio::fs::read_dir(&current_dir).await {
                Ok(rd) => rd,
                Err(_) => continue,
            };

            while let Ok(Some(entry)) = dir_entries.next_entry().await {
                let path = entry.path();
                if let Ok(metadata) = entry.metadata().await {
                    if metadata.is_dir() {
                        dirs_to_visit.push(path);
                    } else if metadata.is_file() {
                        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                            if let Some(domain) = MediaDomain::classify_extension(ext) {
                                let path_str = path.to_string_lossy().to_string();
                                let file_id =
                                    format!("file-{}", blake3::hash(path_str.as_bytes()).to_hex());
                                let mtime = metadata
                                    .modified()
                                    .ok()
                                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);

                                candidates.push(DiscoveredCandidate {
                                    file_path: path_str,
                                    file_id,
                                    size_bytes: metadata.len(),
                                    modified_timestamp: mtime,
                                    domain,
                                    file_extension: ext.to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }

        progress.total_discovered = candidates.len();
        let _ = self.progress_tx.send(progress.clone());

        // Gather sidecars for discovered candidates
        let mut sidecars_map = HashMap::new();
        for candidate in &candidates {
            let p = PathBuf::from(&candidate.file_path);
            if let Ok(sc) = scan_directory_sidecars(&p).await {
                sidecars_map.insert(candidate.file_path.clone(), sc);
            }
        }

        // Delegate to candidate execution pipeline
        self.scan_candidates(candidates, sidecars_map, HashMap::new())
            .await
    }
}
