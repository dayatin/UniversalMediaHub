//! Real-time Storage Analytics, OS Disk Telemetry & Duplicate Candidate Inspection (`Subphase 5.1.1`).
//!
//! Aggregates physical OS drive telemetry, per-root recursive tree footprint,
//! file-category breakdown, largest files, and BLAKE3-verified duplicate clusters
//! inside `tokio::task::spawn_blocking` with per-root caching so subsequent requests
//! complete in `< 100ms` with strict per-root ACL isolation.

#![forbid(unsafe_code)]

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::RwLock,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use umh_storage::{
    governance::dedup::DeduplicationEngine, guess_mime_type, OsDiskVolumeStats, StorageAccessMode,
    StorageRootStatus, StorageRootView, StorageStudioManager,
};

use crate::{
    middleware::{acl::can_read_root, auth::AuthenticatedSession, error::ApiErrorResponse},
    state::AppState,
};

const CACHE_TTL_SECS: u64 = 30;
const MIN_DUPLICATE_SIZE_BYTES: u64 = 1024;
const MAX_LARGEST_FILES: usize = 15;
const MAX_DUPLICATE_GROUPS: usize = 25;

/// Supported high-level file categories for Storage Analytics charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalyticsCategory {
    /// Video containers and streams.
    Video,
    /// Photos and raster/vector images.
    Image,
    /// Music and audio tracks.
    Audio,
    /// PDFs, Office docs, spreadsheets, presentations.
    Document,
    /// Source code, markdown, config, logs, plain text.
    CodeText,
    /// Compressed archives and disk images.
    Archive,
    /// Unclassified binary files.
    Other,
}

impl AnalyticsCategory {
    fn label(self) -> &'static str {
        match self {
            Self::Video => "Videos",
            Self::Image => "Photos & Images",
            Self::Audio => "Audio & Music",
            Self::Document => "Documents & PDFs",
            Self::CodeText => "Code, Markdown & Text",
            Self::Archive => "Archives & Packages",
            Self::Other => "Other Files",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Image => "image",
            Self::Audio => "audio",
            Self::Document => "document",
            Self::CodeText => "code_text",
            Self::Archive => "archive",
            Self::Other => "other",
        }
    }

    fn classify(filename: &str, mime: Option<&str>) -> Self {
        let lower = filename.to_ascii_lowercase();
        let ext = lower.rsplit('.').next().unwrap_or("");
        if let Some(m) = mime {
            if m.starts_with("video/") {
                return Self::Video;
            }
            if m.starts_with("image/") {
                return Self::Image;
            }
            if m.starts_with("audio/") {
                return Self::Audio;
            }
            if m == "application/pdf" || m.contains("officedocument") || ext == "pdf" {
                return Self::Document;
            }
            if m.starts_with("text/")
                || matches!(
                    m,
                    "application/json"
                        | "application/xml"
                        | "application/javascript"
                        | "application/typescript"
                        | "application/yaml"
                        | "application/toml"
                        | "application/sql"
                )
            {
                return Self::CodeText;
            }
            if matches!(
                m,
                "application/zip"
                    | "application/x-tar"
                    | "application/gzip"
                    | "application/x-7z-compressed"
            ) {
                return Self::Archive;
            }
        }
        match ext {
            "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" | "ts" | "mpg" | "mpeg" | "wmv"
            | "flv" => Self::Video,
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "heic" | "heif" => {
                Self::Image
            }
            "mp3" | "flac" | "aac" | "ogg" | "oga" | "wav" | "m4a" | "opus" | "wma" => Self::Audio,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" => {
                Self::Document
            }
            "txt" | "md" | "markdown" | "json" | "xml" | "csv" | "html" | "htm" | "css"
            | "scss" | "js" | "mjs" | "cjs" | "jsx" | "tsx" | "rs" | "py" | "go" | "svelte"
            | "yaml" | "yml" | "toml" | "ini" | "conf" | "log" | "sql" | "sh" | "ps1" | "bat"
            | "nfo" | "vtt" | "srt" | "ass" => Self::CodeText,
            "zip" | "tar" | "gz" | "7z" | "rar" | "xz" | "iso" => Self::Archive,
            _ => Self::Other,
        }
    }
}

/// Physical OS volume entry in storage analytics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalVolumeAnalytics {
    /// Canonical OS mount / drive key (e.g. `"D:\\"` or `"/"`).
    pub volume_key: String,
    /// Total physical disk capacity reported by the OS.
    pub total_bytes: u64,
    /// Used physical disk bytes reported by the OS.
    pub used_bytes: u64,
    /// Free physical disk bytes reported by the OS.
    pub available_bytes: u64,
    /// Utilization percentage (0.0 to 100.0).
    pub usage_percentage: f64,
    /// Storage root IDs enrolled on this physical volume.
    pub root_ids: Vec<String>,
}

/// Per-root storage analytics summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RootAnalyticsSummary {
    /// Enrolled root ID.
    pub root_id: String,
    /// Friendly root name.
    pub name: String,
    /// Canonical path.
    pub canonical_host_path: String,
    /// Access mode string (`ReadWrite` or `ReadOnly`).
    pub access_mode: StorageAccessMode,
    /// Lifecycle status.
    pub status: StorageRootStatus,
    /// OS volume key backing this root.
    pub physical_volume_key: Option<String>,
    /// Physical drive total capacity in bytes.
    pub physical_total_bytes: u64,
    /// Physical drive used bytes.
    pub physical_used_bytes: u64,
    /// Physical drive free bytes.
    pub physical_available_bytes: u64,
    /// Optional configured logical quota in bytes.
    pub quota_bytes: Option<u64>,
    /// Recursive byte sum of files inside this enrolled folder sandbox.
    pub tree_used_bytes: u64,
    /// Count of regular files inside this enrolled folder.
    pub file_count: usize,
    /// Count of directories inside this enrolled folder.
    pub dir_count: usize,
}

/// Category breakdown slice.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryBreakdownItem {
    /// Machine-readable category key (`video`, `image`, `audio`, `document`, `code_text`, `archive`, `other`).
    pub category: String,
    /// Human-readable display label.
    pub label: String,
    /// Total bytes in this category across readable roots.
    pub bytes: u64,
    /// File count in this category.
    pub file_count: usize,
    /// Share of analyzed tree bytes (0.0 to 100.0).
    pub percentage: f64,
}

/// Largest file record surfaced in Storage Analytics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargestFileEntry {
    /// Owning storage root ID.
    pub root_id: String,
    /// Owning storage root name.
    pub root_name: String,
    /// Virtual VFS path inside the root.
    pub path: String,
    /// Filename.
    pub name: String,
    /// Exact size in bytes.
    pub size_bytes: u64,
    /// High-level category key.
    pub category: String,
    /// Guessed MIME type.
    pub mime_type: Option<String>,
    /// Modified timestamp (Unix epoch seconds).
    pub modified_epoch_secs: u64,
}

/// Individual file reference inside a duplicate candidate cluster.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateFileRef {
    /// Owning storage root ID.
    pub root_id: String,
    /// Owning storage root name.
    pub root_name: String,
    /// Virtual VFS path inside the root.
    pub path: String,
    /// Filename.
    pub name: String,
}

/// Verified identical-content duplicate cluster.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateClusterSummary {
    /// Full BLAKE3 hex content hash.
    pub blake3_hash: String,
    /// Size of each identical file in bytes.
    pub size_bytes: u64,
    /// Potential reclaimable bytes (`size_bytes * (files.len() - 1)`).
    pub reclaimable_bytes: u64,
    /// Matching file locations across readable roots.
    pub files: Vec<DuplicateFileRef>,
}

/// Overall aggregated Storage Analytics summary block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageAnalyticsTotals {
    /// Total readable enrolled roots analyzed.
    pub total_roots: usize,
    /// Distinct physical OS volumes backing those roots.
    pub physical_volumes_count: usize,
    /// Deduplicated real OS disk total capacity in bytes.
    pub physical_total_bytes: u64,
    /// Deduplicated real OS disk used bytes.
    pub physical_used_bytes: u64,
    /// Deduplicated real OS disk available free bytes.
    pub physical_available_bytes: u64,
    /// Total bytes across analyzed files inside enrolled folders.
    pub tree_used_bytes: u64,
    /// Total regular file count across readable roots.
    pub total_files: usize,
    /// Total directory count across readable roots.
    pub total_dirs: usize,
    /// Number of verified duplicate content clusters.
    pub duplicate_groups: usize,
    /// Total duplicate file count (including extras).
    pub duplicate_files: usize,
    /// Total reclaimable space if duplicates were consolidated/removed.
    pub reclaimable_bytes: u64,
}

/// Complete response payload for `GET /api/v1/storage/analytics`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageAnalyticsResponse {
    /// Unix epoch timestamp when cached tree scan completed.
    pub generated_at_epoch_secs: u64,
    /// True when served directly from cache within TTL.
    pub cache_hit: bool,
    /// End-to-end handler processing duration in milliseconds.
    pub compute_ms: u64,
    /// High-level totals.
    pub summary: StorageAnalyticsTotals,
    /// Real physical OS volume breakdowns.
    pub physical_volumes: Vec<PhysicalVolumeAnalytics>,
    /// Per-root analytics summaries.
    pub roots: Vec<RootAnalyticsSummary>,
    /// File-type category breakdown sorted descending by bytes.
    pub categories: Vec<CategoryBreakdownItem>,
    /// Top largest files across readable roots.
    pub largest_files: Vec<LargestFileEntry>,
    /// Verified BLAKE3 duplicate candidate clusters.
    pub duplicate_candidates: Vec<DuplicateClusterSummary>,
}

#[derive(Debug, Clone)]
struct ScannedFileRecord {
    root_id: String,
    root_name: String,
    rel_path: String,
    host_path: PathBuf,
    name: String,
    size_bytes: u64,
    modified_epoch_secs: u64,
    category: AnalyticsCategory,
    mime_type: Option<String>,
}

#[derive(Debug, Clone)]
struct CachedRootAnalytics {
    root_id: String,
    physical_volume: Option<OsDiskVolumeStats>,
    tree_used_bytes: u64,
    file_count: usize,
    dir_count: usize,
    category_bytes: BTreeMap<AnalyticsCategory, (u64, usize)>,
    files: Vec<ScannedFileRecord>,
}

/// Thread-safe cached analytics state attached to `AppState`.
#[derive(Debug, Default)]
pub struct StorageAnalyticsCache {
    entries: RwLock<HashMap<String, (u64, CachedRootAnalytics)>>,
}

impl StorageAnalyticsCache {
    /// Creates an empty analytics cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Invalidates cached analytics for all roots (called after transfers, deletes, commits, or root changes).
    pub fn invalidate_all(&self) {
        if let Ok(mut guard) = self.entries.write() {
            guard.clear();
        }
    }

    /// Invalidates cached analytics for a specific storage root ID.
    pub fn invalidate_root(&self, root_id: &str) {
        if let Ok(mut guard) = self.entries.write() {
            guard.remove(root_id);
        }
    }
}

/// Optional query parameters for `GET /api/v1/storage/analytics`.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct AnalyticsQueryParams {
    /// Forces recomputation of cached root scans when `true`.
    #[serde(default)]
    pub refresh: Option<bool>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn compute_full_blake3(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().to_hex().to_string())
}

fn scan_single_root_blocking(root: StorageRootView) -> CachedRootAnalytics {
    let base_dir = PathBuf::from(&root.canonical_host_path);
    let physical_volume = StorageStudioManager::probe_os_disk_volume(&base_dir);
    let mut tree_used_bytes = 0u64;
    let mut file_count = 0usize;
    let mut dir_count = 0usize;
    let mut category_bytes: BTreeMap<AnalyticsCategory, (u64, usize)> = BTreeMap::new();
    let mut files = Vec::new();

    if root.status != StorageRootStatus::Offline && base_dir.exists() && base_dir.is_dir() {
        let mut stack = vec![base_dir.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name == ".umh-staging" || name == ".umh-versions" || name.starts_with(".umh-") {
                    continue;
                }
                let path = entry.path();
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                if meta.is_dir() {
                    dir_count += 1;
                    stack.push(path);
                } else if meta.is_file() {
                    let size = meta.len();
                    let modified_epoch_secs = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let mime = guess_mime_type(&name);
                    let cat = AnalyticsCategory::classify(&name, mime.as_deref());
                    let rel_path = path
                        .strip_prefix(&base_dir)
                        .map(|p| format!("/{}", p.to_string_lossy().replace('\\', "/")))
                        .unwrap_or_else(|_| format!("/{name}"));

                    tree_used_bytes = tree_used_bytes.saturating_add(size);
                    file_count += 1;
                    let slot = category_bytes.entry(cat).or_insert((0, 0));
                    slot.0 = slot.0.saturating_add(size);
                    slot.1 += 1;

                    files.push(ScannedFileRecord {
                        root_id: root.root_id.clone(),
                        root_name: root.name.clone(),
                        rel_path,
                        host_path: path,
                        name,
                        size_bytes: size,
                        modified_epoch_secs,
                        category: cat,
                        mime_type: mime,
                    });
                }
            }
        }
    }

    CachedRootAnalytics {
        root_id: root.root_id,
        physical_volume,
        tree_used_bytes,
        file_count,
        dir_count,
        category_bytes,
        files,
    }
}

fn aggregate_analytics_for_roots(
    roots: Vec<StorageRootView>,
    per_root: HashMap<String, CachedRootAnalytics>,
    cache_hit: bool,
    generated_at_epoch_secs: u64,
    compute_ms: u64,
) -> StorageAnalyticsResponse {
    let mut vol_map: BTreeMap<String, PhysicalVolumeAnalytics> = BTreeMap::new();
    let mut root_summaries = Vec::with_capacity(roots.len());
    let mut cat_totals: BTreeMap<AnalyticsCategory, (u64, usize)> = BTreeMap::new();
    let mut all_files: Vec<ScannedFileRecord> = Vec::new();
    let mut total_tree_bytes = 0u64;
    let mut total_files = 0usize;
    let mut total_dirs = 0usize;

    for root in &roots {
        let cached = per_root.get(&root.root_id);
        let phys_vol = cached.and_then(|c| c.physical_volume.clone()).or_else(|| {
            root.physical_volume_key
                .as_ref()
                .map(|k| OsDiskVolumeStats {
                    volume_key: k.clone(),
                    total_bytes: root.physical_total_bytes,
                    used_bytes: root.physical_used_bytes,
                    available_bytes: root.physical_available_bytes,
                })
        });

        let (phys_key, phys_total, phys_used, phys_avail) = match &phys_vol {
            Some(v) if v.total_bytes > 0 => (
                Some(v.volume_key.clone()),
                v.total_bytes,
                v.used_bytes,
                v.available_bytes,
            ),
            _ => (
                root.physical_volume_key.clone(),
                root.physical_total_bytes.max(root.total_bytes),
                root.physical_used_bytes.max(root.used_bytes),
                root.physical_available_bytes.max(root.available_bytes),
            ),
        };

        if let Some(ref key) = phys_key {
            let entry = vol_map.entry(key.clone()).or_insert_with(|| {
                let pct = if phys_total > 0 {
                    (phys_used as f64 / phys_total as f64) * 100.0
                } else {
                    0.0
                };
                PhysicalVolumeAnalytics {
                    volume_key: key.clone(),
                    total_bytes: phys_total,
                    used_bytes: phys_used,
                    available_bytes: phys_avail,
                    usage_percentage: (pct * 100.0).round() / 100.0,
                    root_ids: Vec::new(),
                }
            });
            entry.root_ids.push(root.root_id.clone());
        }

        let (tree_used, files_n, dirs_n) = if let Some(c) = cached {
            total_tree_bytes = total_tree_bytes.saturating_add(c.tree_used_bytes);
            total_files += c.file_count;
            total_dirs += c.dir_count;
            for (&cat, &(b, cnt)) in &c.category_bytes {
                let slot = cat_totals.entry(cat).or_insert((0, 0));
                slot.0 = slot.0.saturating_add(b);
                slot.1 += cnt;
            }
            all_files.extend(c.files.iter().cloned());
            (c.tree_used_bytes, c.file_count, c.dir_count)
        } else {
            (0, 0, 0)
        };

        root_summaries.push(RootAnalyticsSummary {
            root_id: root.root_id.clone(),
            name: root.name.clone(),
            canonical_host_path: root.canonical_host_path.clone(),
            access_mode: root.access_mode,
            status: root.status,
            physical_volume_key: phys_key,
            physical_total_bytes: phys_total,
            physical_used_bytes: phys_used,
            physical_available_bytes: phys_avail,
            quota_bytes: root.quota_bytes,
            tree_used_bytes: tree_used,
            file_count: files_n,
            dir_count: dirs_n,
        });
    }

    let physical_volumes: Vec<PhysicalVolumeAnalytics> = vol_map.into_values().collect();
    let phys_total_sum: u64 = physical_volumes.iter().map(|v| v.total_bytes).sum();
    let phys_used_sum: u64 = physical_volumes.iter().map(|v| v.used_bytes).sum();
    let phys_avail_sum: u64 = physical_volumes.iter().map(|v| v.available_bytes).sum();

    let mut categories: Vec<CategoryBreakdownItem> = [
        AnalyticsCategory::Video,
        AnalyticsCategory::Image,
        AnalyticsCategory::Audio,
        AnalyticsCategory::Document,
        AnalyticsCategory::CodeText,
        AnalyticsCategory::Archive,
        AnalyticsCategory::Other,
    ]
    .into_iter()
    .map(|cat| {
        let (bytes, count) = cat_totals.get(&cat).copied().unwrap_or((0, 0));
        let pct = if total_tree_bytes > 0 {
            (bytes as f64 / total_tree_bytes as f64) * 100.0
        } else {
            0.0
        };
        CategoryBreakdownItem {
            category: cat.key().to_string(),
            label: cat.label().to_string(),
            bytes,
            file_count: count,
            percentage: (pct * 10.0).round() / 10.0,
        }
    })
    .collect();
    categories.sort_by_key(|b| std::cmp::Reverse(b.bytes));

    all_files.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.name.cmp(&b.name))
    });
    let largest_files: Vec<LargestFileEntry> = all_files
        .iter()
        .take(MAX_LARGEST_FILES)
        .map(|f| LargestFileEntry {
            root_id: f.root_id.clone(),
            root_name: f.root_name.clone(),
            path: f.rel_path.clone(),
            name: f.name.clone(),
            size_bytes: f.size_bytes,
            category: f.category.key().to_string(),
            mime_type: f.mime_type.clone(),
            modified_epoch_secs: f.modified_epoch_secs,
        })
        .collect();

    // Two-phase duplicate candidate verification (size -> sparse hash -> full BLAKE3 hash)
    let mut by_size: HashMap<u64, Vec<&ScannedFileRecord>> = HashMap::new();
    for f in &all_files {
        if f.size_bytes >= MIN_DUPLICATE_SIZE_BYTES {
            by_size.entry(f.size_bytes).or_default().push(f);
        }
    }

    let mut by_full_hash: HashMap<String, Vec<&ScannedFileRecord>> = HashMap::new();
    for group in by_size.into_values() {
        if group.len() < 2 {
            continue;
        }
        let mut by_sparse: HashMap<String, Vec<&ScannedFileRecord>> = HashMap::new();
        for f in group {
            if let Ok((sparse, _)) = DeduplicationEngine::compute_sparse_sample_hash(&f.host_path) {
                by_sparse.entry(sparse).or_default().push(f);
            }
        }
        for sparse_group in by_sparse.into_values() {
            if sparse_group.len() < 2 {
                continue;
            }
            for f in sparse_group {
                if let Some(full) = compute_full_blake3(&f.host_path) {
                    by_full_hash.entry(full).or_default().push(f);
                }
            }
        }
    }

    let mut duplicate_candidates: Vec<DuplicateClusterSummary> = by_full_hash
        .into_iter()
        .filter_map(|(hash, items)| {
            if items.len() < 2 {
                return None;
            }
            let size_bytes = items[0].size_bytes;
            let reclaimable_bytes = size_bytes.saturating_mul((items.len() - 1) as u64);
            let files = items
                .into_iter()
                .map(|f| DuplicateFileRef {
                    root_id: f.root_id.clone(),
                    root_name: f.root_name.clone(),
                    path: f.rel_path.clone(),
                    name: f.name.clone(),
                })
                .collect();
            Some(DuplicateClusterSummary {
                blake3_hash: hash,
                size_bytes,
                reclaimable_bytes,
                files,
            })
        })
        .collect();
    duplicate_candidates.sort_by_key(|b| std::cmp::Reverse(b.reclaimable_bytes));
    let duplicate_groups = duplicate_candidates.len();
    let duplicate_files: usize = duplicate_candidates.iter().map(|d| d.files.len()).sum();
    let reclaimable_bytes: u64 = duplicate_candidates
        .iter()
        .map(|d| d.reclaimable_bytes)
        .sum();
    duplicate_candidates.truncate(MAX_DUPLICATE_GROUPS);

    StorageAnalyticsResponse {
        generated_at_epoch_secs,
        cache_hit,
        compute_ms,
        summary: StorageAnalyticsTotals {
            total_roots: roots.len(),
            physical_volumes_count: physical_volumes.len(),
            physical_total_bytes: phys_total_sum,
            physical_used_bytes: phys_used_sum,
            physical_available_bytes: phys_avail_sum,
            tree_used_bytes: total_tree_bytes,
            total_files,
            total_dirs,
            duplicate_groups,
            duplicate_files,
            reclaimable_bytes,
        },
        physical_volumes,
        roots: root_summaries,
        categories,
        largest_files,
        duplicate_candidates,
    }
}

async fn compute_analytics_response(
    state: &AppState,
    session: &AuthenticatedSession,
    force_refresh: bool,
) -> Result<StorageAnalyticsResponse, ApiErrorResponse> {
    let start = Instant::now();
    let now = now_secs();
    let readable_roots: Vec<StorageRootView> = state
        .storage_manager
        .list_roots()
        .into_iter()
        .filter(|r| can_read_root(state, session.account_id(), session.role(), &r.root_id))
        .collect();

    let mut per_root: HashMap<String, CachedRootAnalytics> = HashMap::new();
    let mut missing_roots = Vec::new();
    let mut newest_ts = 0u64;

    if !force_refresh {
        if let Ok(guard) = state.storage_analytics_cache.entries.read() {
            for root in &readable_roots {
                if let Some((cached_at, data)) = guard.get(&root.root_id) {
                    if now.saturating_sub(*cached_at) < CACHE_TTL_SECS {
                        per_root.insert(root.root_id.clone(), data.clone());
                        newest_ts = newest_ts.max(*cached_at);
                        continue;
                    }
                }
                missing_roots.push(root.clone());
            }
        } else {
            missing_roots = readable_roots.clone();
        }
    } else {
        missing_roots = readable_roots.clone();
    }

    let cache_hit = missing_roots.is_empty();
    if !missing_roots.is_empty() {
        let computed = tokio::task::spawn_blocking(move || {
            missing_roots
                .into_iter()
                .map(scan_single_root_blocking)
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| {
            ApiErrorResponse::internal_error(format!("Storage analytics task failed: {e}"))
        })?;

        let stamped = now_secs();
        newest_ts = stamped;
        if let Ok(mut guard) = state.storage_analytics_cache.entries.write() {
            let valid_ids: HashSet<String> = state
                .storage_manager
                .list_roots()
                .into_iter()
                .map(|r| r.root_id)
                .collect();
            guard.retain(|k, _| valid_ids.contains(k));
            for item in computed {
                guard.insert(item.root_id.clone(), (stamped, item.clone()));
                per_root.insert(item.root_id.clone(), item);
            }
        }
    }

    if newest_ts == 0 {
        newest_ts = now;
    }

    let resp = tokio::task::spawn_blocking(move || {
        aggregate_analytics_for_roots(
            readable_roots,
            per_root,
            cache_hit,
            newest_ts,
            start.elapsed().as_millis() as u64,
        )
    })
    .await
    .map_err(|e| {
        ApiErrorResponse::internal_error(format!("Storage analytics aggregation failed: {e}"))
    })?;

    Ok(resp)
}

/// Returns cached real OS drive capacities, file-type breakdown, largest files, and duplicates (`GET /api/v1/storage/analytics`).
pub async fn get_storage_analytics(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(query): Query<AnalyticsQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let payload =
        compute_analytics_response(&state, &session, query.refresh.unwrap_or(false)).await?;
    Ok((StatusCode::OK, Json(payload)).into_response())
}

/// Forces a synchronous cache rebuild of Storage Analytics (`POST /api/v1/storage/analytics/refresh`).
pub async fn refresh_storage_analytics(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let payload = compute_analytics_response(&state, &session, true).await?;
    Ok((StatusCode::OK, Json(payload)).into_response())
}
