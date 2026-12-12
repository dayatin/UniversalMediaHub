//! Asynchronous WebVTT Trickplay Sprite Sheet Generator (`Subphase 4.2.2`).
//!
//! Extracts timeline thumbnail mosaic grids (`sprite_000.jpg`, `sprite_001.jpg`, ...) via FFmpeg
//! and generates a W3C WebVTT cue index (`cues.vtt`) using spatial media fragment coordinates
//! (`sprite_000.jpg#xywh=x,y,w,h`). Designed to run asynchronously behind a bounded semaphore
//! during library scans without blocking metadata discovery or probing.

#![forbid(unsafe_code)]

use crate::error::{MediaError, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tracing::{debug, info};

/// Default trickplay sprite frame sampling interval in seconds.
pub const DEFAULT_TRICKPLAY_INTERVAL_SECS: u32 = 10;

/// Default horizontal columns per sprite mosaic sheet.
pub const DEFAULT_TRICKPLAY_COLUMNS: u32 = 5;

/// Default vertical rows per sprite mosaic sheet.
pub const DEFAULT_TRICKPLAY_ROWS: u32 = 5;

/// Default width in pixels of each thumbnail tile in the sprite sheet.
pub const DEFAULT_TRICKPLAY_TILE_WIDTH: u32 = 160;

/// Default height in pixels of each thumbnail tile in the sprite sheet.
pub const DEFAULT_TRICKPLAY_TILE_HEIGHT: u32 = 90;

/// Default concurrent background FFmpeg trickplay extraction jobs during library scans.
pub const DEFAULT_TRICKPLAY_MAX_CONCURRENT: usize = 2;

/// Default timeout per FFmpeg trickplay extraction job in seconds.
pub const DEFAULT_TRICKPLAY_TIMEOUT_SECS: u64 = 60;

/// Configuration controlling WebVTT trickplay sprite sheet generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrickplayConfig {
    /// Whether scan-time trickplay generation is enabled.
    pub enabled: bool,
    /// Path to FFmpeg executable (defaults to `UMH_FFMPEG_PATH` or `"ffmpeg"`).
    pub ffmpeg_path: PathBuf,
    /// Root directory where per-media trickplay sprite folders (`<media_id>/cues.vtt`) live.
    pub output_dir: PathBuf,
    /// Timeline interval in seconds between extracted preview frames (clamped `2..=60`).
    pub interval_secs: u32,
    /// Columns per JPEG sprite grid (clamped `1..=20`).
    pub tile_columns: u32,
    /// Rows per JPEG sprite grid (clamped `1..=20`).
    pub tile_rows: u32,
    /// Pixel width of a single tile (clamped `64..=640`).
    pub tile_width: u32,
    /// Pixel height of a single tile (clamped `36..=360`).
    pub tile_height: u32,
    /// Maximum concurrent background FFmpeg sprite extraction processes (clamped `1..=8`).
    pub max_concurrent_jobs: usize,
    /// Timeout ceiling per sprite extraction job in seconds.
    pub timeout_secs: u64,
}

impl TrickplayConfig {
    /// Creates a trickplay configuration targeting `output_dir`.
    pub fn with_output_dir(output_dir: impl Into<PathBuf>) -> Self {
        let ffmpeg_path = std::env::var("UMH_FFMPEG_PATH")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty() && !v.contains('\0'))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("ffmpeg"));
        Self {
            enabled: true,
            ffmpeg_path,
            output_dir: output_dir.into(),
            interval_secs: DEFAULT_TRICKPLAY_INTERVAL_SECS,
            tile_columns: DEFAULT_TRICKPLAY_COLUMNS,
            tile_rows: DEFAULT_TRICKPLAY_ROWS,
            tile_width: DEFAULT_TRICKPLAY_TILE_WIDTH,
            tile_height: DEFAULT_TRICKPLAY_TILE_HEIGHT,
            max_concurrent_jobs: DEFAULT_TRICKPLAY_MAX_CONCURRENT,
            timeout_secs: DEFAULT_TRICKPLAY_TIMEOUT_SECS,
        }
    }

    fn effective_interval(&self) -> u32 {
        self.interval_secs.clamp(2, 60)
    }

    fn effective_columns(&self) -> u32 {
        self.tile_columns.clamp(1, 20)
    }

    fn effective_rows(&self) -> u32 {
        self.tile_rows.clamp(1, 20)
    }

    fn effective_tile_width(&self) -> u32 {
        self.tile_width.clamp(64, 640)
    }

    fn effective_tile_height(&self) -> u32 {
        self.tile_height.clamp(36, 360)
    }
}

impl Default for TrickplayConfig {
    fn default() -> Self {
        Self::with_output_dir(std::env::temp_dir().join("umh_trickplay"))
    }
}

/// Request queued for background trickplay sprite generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrickplayJobRequest {
    /// Canonical catalog media item identifier.
    pub media_id: String,
    /// Source media file path on disk.
    pub input_path: PathBuf,
    /// Media runtime duration in seconds.
    pub duration_secs: u32,
}

/// Generated WebVTT + sprite mosaic output metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrickplaySpriteResult {
    /// Media item identifier.
    pub media_id: String,
    /// Path to generated `cues.vtt` WebVTT cue sheet.
    pub cues_vtt_path: PathBuf,
    /// Generated sprite JPEG paths in ascending sheet order.
    pub sprite_paths: Vec<PathBuf>,
    /// Number of timeline cues written into `cues.vtt`.
    pub total_cues: usize,
    /// Tile columns per sheet.
    pub sprite_columns: u32,
    /// Tile rows per sheet.
    pub sprite_rows: u32,
    /// Width of each tile in pixels.
    pub tile_width: u32,
    /// Height of each tile in pixels.
    pub tile_height: u32,
    /// Timeline seconds covered per tile.
    pub interval_secs: u32,
    /// Whether existing on-disk trickplay artifacts were reused without re-running FFmpeg.
    pub reused_cached: bool,
}

fn sanitize_os_arg(value: &str) -> Result<OsString> {
    if value.contains('\0') {
        return Err(MediaError::Io(
            "Null byte rejected in trickplay FFmpeg argument".to_string(),
        ));
    }
    Ok(OsString::from(value))
}

fn sanitize_media_folder_id(media_id: &str) -> String {
    let cleaned: String = media_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "media_item".to_string()
    } else {
        cleaned
    }
}

/// Formats `total_secs` into WebVTT timestamp syntax (`HH:MM:SS.000`).
pub fn format_webvtt_timestamp(total_secs: u64) -> String {
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    format!("{h:02}:{m:02}:{s:02}.000")
}

/// Renders a complete WebVTT sprite sheet cue document using `#xywh=x,y,w,h` coordinates.
///
/// Returns `(vtt_contents, cue_count)`.
pub fn render_trickplay_sprite_vtt(
    duration_secs: u32,
    config: &TrickplayConfig,
    sprite_prefix: &str,
) -> (String, usize) {
    let interval = u64::from(config.effective_interval());
    let cols = u64::from(config.effective_columns());
    let rows = u64::from(config.effective_rows());
    let tile_w = u64::from(config.effective_tile_width());
    let tile_h = u64::from(config.effective_tile_height());
    let per_sheet = (cols * rows).max(1);
    let total_secs = u64::from(duration_secs.max(1));

    let mut vtt = String::from("WEBVTT\n\n");
    let mut cue_idx = 0u64;
    let mut cur = 0u64;

    while cur < total_secs {
        let end = (cur + interval).min(total_secs);
        let sheet_idx = cue_idx / per_sheet;
        let tile_in_sheet = cue_idx % per_sheet;
        let col = tile_in_sheet % cols;
        let row = tile_in_sheet / cols;
        let x = col * tile_w;
        let y = row * tile_h;

        vtt.push_str(&format!(
            "{} --> {}\n{}sprite_{sheet_idx:03}.jpg#xywh={x},{y},{tile_w},{tile_h}\n\n",
            format_webvtt_timestamp(cur),
            format_webvtt_timestamp(end),
            sprite_prefix,
        ));

        cue_idx += 1;
        cur += interval;
    }

    let cue_count = usize::try_from(cue_idx).unwrap_or(usize::MAX);
    (vtt, cue_count)
}

/// Builds sanitized FFmpeg arguments to generate JPEG sprite sheets for a single media file.
pub fn build_trickplay_sprite_args(
    input_path: &Path,
    output_pattern: &Path,
    config: &TrickplayConfig,
) -> Result<Vec<OsString>> {
    let input_str = input_path.to_string_lossy();
    if input_str.contains('\0') {
        return Err(MediaError::Io(
            "Null byte rejected in trickplay input path".to_string(),
        ));
    }
    let output_str = output_pattern.to_string_lossy();
    if output_str.contains('\0') {
        return Err(MediaError::Io(
            "Null byte rejected in trickplay output pattern".to_string(),
        ));
    }

    let interval = config.effective_interval();
    let cols = config.effective_columns();
    let rows = config.effective_rows();
    let tile_w = config.effective_tile_width();
    let tile_h = config.effective_tile_height();

    let vf_expr = format!(
        "fps=1/{interval},scale={tile_w}:{tile_h}:force_original_aspect_ratio=decrease,pad={tile_w}:{tile_h}:(ow-iw)/2:(oh-ih)/2,tile={cols}x{rows}"
    );

    let mut args = Vec::with_capacity(18);
    args.push(sanitize_os_arg("-nostdin")?);
    args.push(sanitize_os_arg("-hide_banner")?);
    args.push(sanitize_os_arg("-loglevel")?);
    args.push(sanitize_os_arg("warning")?);
    args.push(sanitize_os_arg("-skip_frame")?);
    args.push(sanitize_os_arg("nokey")?);
    args.push(sanitize_os_arg("-i")?);
    args.push(OsString::from(input_path));
    args.push(sanitize_os_arg("-vf")?);
    args.push(sanitize_os_arg(&vf_expr)?);
    args.push(sanitize_os_arg("-vsync")?);
    args.push(sanitize_os_arg("vfr")?);
    args.push(sanitize_os_arg("-q:v")?);
    args.push(sanitize_os_arg("5")?);
    args.push(sanitize_os_arg("-y")?);
    args.push(OsString::from(output_pattern));
    Ok(args)
}

/// Execution backend trait for sprite mosaic extraction (production subprocess or mock in tests).
#[async_trait]
pub trait TrickplayCommandRunner: Send + Sync {
    /// Generates sprite mosaic JPEGs inside `item_dir` (`sprite_000.jpg`, ...), returning created paths.
    async fn generate_sprites(
        &self,
        input_path: &Path,
        item_dir: &Path,
        config: &TrickplayConfig,
    ) -> Result<Vec<PathBuf>>;
}

/// Production trickplay sprite runner spawning isolated FFmpeg subprocesses.
#[derive(Debug, Default)]
pub struct ProcessTrickplayRunner;

#[async_trait]
impl TrickplayCommandRunner for ProcessTrickplayRunner {
    async fn generate_sprites(
        &self,
        input_path: &Path,
        item_dir: &Path,
        config: &TrickplayConfig,
    ) -> Result<Vec<PathBuf>> {
        tokio::fs::create_dir_all(item_dir).await?;
        let pattern = item_dir.join("sprite_%03d.jpg");
        let args = build_trickplay_sprite_args(input_path, &pattern, config)?;

        let mut cmd = tokio::process::Command::new(&config.ffmpeg_path);
        cmd.args(&args);
        cmd.stdout(Stdio::null());
        cmd.stderr(Stdio::null());
        cmd.kill_on_drop(true);

        let child = cmd.spawn().map_err(|e| {
            MediaError::Io(format!("Failed to spawn FFmpeg for trickplay sprites: {e}"))
        })?;

        let timeout_dur = Duration::from_secs(config.timeout_secs.max(5));
        let output = tokio::time::timeout(timeout_dur, child.wait_with_output())
            .await
            .map_err(|_| MediaError::ProbeTimeout {
                path: input_path.display().to_string(),
                timeout_secs: timeout_dur.as_secs(),
            })??;

        if !output.status.success() {
            return Err(MediaError::Io(format!(
                "FFmpeg trickplay sprite generation exited with status {}",
                output.status
            )));
        }

        collect_sprite_paths(item_dir).await
    }
}

/// Deterministic mock runner for tests emitting synthetic JPEG sprite files without FFmpeg.
#[derive(Debug, Default)]
pub struct MockTrickplayRunner;

#[async_trait]
impl TrickplayCommandRunner for MockTrickplayRunner {
    async fn generate_sprites(
        &self,
        _input_path: &Path,
        item_dir: &Path,
        _config: &TrickplayConfig,
    ) -> Result<Vec<PathBuf>> {
        tokio::fs::create_dir_all(item_dir).await?;
        let sprite_path = item_dir.join("sprite_000.jpg");
        // Minimal valid JPEG SOI/EOI stub bytes
        tokio::fs::write(&sprite_path, [0xFF, 0xD8, 0xFF, 0xD9]).await?;
        Ok(vec![sprite_path])
    }
}

async fn collect_sprite_paths(item_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    let mut rd = match tokio::fs::read_dir(item_dir).await {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(paths),
        Err(e) => return Err(MediaError::from(e)),
    };
    while let Some(entry) = rd.next_entry().await? {
        let path = entry.path();
        let is_sprite = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("sprite_") && n.ends_with(".jpg"));
        if is_sprite {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

/// Asynchronous semaphore-bounded WebVTT trickplay sprite generator.
pub struct TrickplayGenerator {
    config: TrickplayConfig,
    runner: Arc<dyn TrickplayCommandRunner>,
    semaphore: Arc<Semaphore>,
}

impl TrickplayGenerator {
    /// Creates a generator backed by the production FFmpeg subprocess runner.
    pub fn new(config: TrickplayConfig) -> Self {
        Self::with_runner(config, Arc::new(ProcessTrickplayRunner))
    }

    /// Creates a generator with an injected [`TrickplayCommandRunner`].
    pub fn with_runner(config: TrickplayConfig, runner: Arc<dyn TrickplayCommandRunner>) -> Self {
        let permits = config.max_concurrent_jobs.clamp(1, 8);
        Self {
            config,
            runner,
            semaphore: Arc::new(Semaphore::new(permits)),
        }
    }

    /// Returns a reference to the generator configuration.
    pub fn config(&self) -> &TrickplayConfig {
        &self.config
    }

    /// Resolves `<output_dir>/<sanitized_media_id>` cleanly.
    pub fn item_output_dir(&self, media_id: &str) -> PathBuf {
        self.config
            .output_dir
            .join(sanitize_media_folder_id(media_id))
    }

    /// Generates (or reuses cached) WebVTT cues + sprite mosaic sheets for a single media item.
    pub async fn generate(&self, request: TrickplayJobRequest) -> Result<TrickplaySpriteResult> {
        let item_dir = self.item_output_dir(&request.media_id);
        let cues_path = item_dir.join("cues.vtt");
        let existing_sprites = collect_sprite_paths(&item_dir).await?;
        let interval = self.config.effective_interval();
        let cols = self.config.effective_columns();
        let rows = self.config.effective_rows();
        let tile_w = self.config.effective_tile_width();
        let tile_h = self.config.effective_tile_height();

        if tokio::fs::try_exists(&cues_path).await.unwrap_or(false) && !existing_sprites.is_empty()
        {
            let (_, total_cues) =
                render_trickplay_sprite_vtt(request.duration_secs, &self.config, "");
            return Ok(TrickplaySpriteResult {
                media_id: request.media_id,
                cues_vtt_path: cues_path,
                sprite_paths: existing_sprites,
                total_cues,
                sprite_columns: cols,
                sprite_rows: rows,
                tile_width: tile_w,
                tile_height: tile_h,
                interval_secs: interval,
                reused_cached: true,
            });
        }

        let _permit =
            self.semaphore.acquire().await.map_err(|_| {
                MediaError::Io("Trickplay concurrency semaphore closed".to_string())
            })?;

        debug!(
            media_id = %request.media_id,
            input = %request.input_path.display(),
            "Generating asynchronous WebVTT trickplay sprite sheet"
        );

        let sprite_paths = self
            .runner
            .generate_sprites(&request.input_path, &item_dir, &self.config)
            .await?;

        let (vtt, total_cues) =
            render_trickplay_sprite_vtt(request.duration_secs, &self.config, "");
        tokio::fs::write(&cues_path, vtt.as_bytes()).await?;

        info!(
            media_id = %request.media_id,
            sheets = sprite_paths.len(),
            cues = total_cues,
            "Generated WebVTT trickplay sprite assets"
        );

        Ok(TrickplaySpriteResult {
            media_id: request.media_id,
            cues_vtt_path: cues_path,
            sprite_paths,
            total_cues,
            sprite_columns: cols,
            sprite_rows: rows,
            tile_width: tile_w,
            tile_height: tile_h,
            interval_secs: interval,
            reused_cached: false,
        })
    }

    /// Enqueues a non-blocking background Tokio task producing trickplay sprites + `cues.vtt`.
    pub fn spawn_async(
        self: &Arc<Self>,
        request: TrickplayJobRequest,
    ) -> tokio::task::JoinHandle<Result<TrickplaySpriteResult>> {
        let generator = Arc::clone(self);
        tokio::spawn(async move { generator.generate(request).await })
    }
}
