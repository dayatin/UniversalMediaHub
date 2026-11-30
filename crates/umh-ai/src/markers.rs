//! Episodic intro and end-credits marker detection engine (`FR-ADV-002`, `FR-AI-003`, `NFR-RES-001`, `NFR-RES-003`).
//!
//! Provides:
//! - Marker intervals (`MarkerType`: Intro, Credits, Recap, Commercial).
//! - Black frame transition and silence detector heuristics.
//! - Audio fingerprint cross-correlation across adjacent TV season episodes.
//! - Preemptive playback yielding and resource cap enforcement.

#![forbid(unsafe_code)]

use crate::engine::{AiConfig, AiProviderType, MediaMarkers};
use crate::error::{AiError, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tracing::debug;

/// Classification of detected media marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MarkerType {
    /// Opening theme or sequence.
    Intro,
    /// Closing credits or scroll.
    Credits,
    /// Episode recap ("Previously on...").
    Recap,
    /// Commercial or broadcast ad break.
    Commercial,
}

impl MarkerType {
    /// Human-readable label for UI buttons and timeline overlays.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Intro => "Intro",
            Self::Credits => "Credits",
            Self::Recap => "Recap",
            Self::Commercial => "Commercial",
        }
    }
}

/// Bounded time interval representing a detected marker segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarkerInterval {
    /// Type of marker.
    pub marker_type: MarkerType,
    /// Start timestamp in seconds.
    pub start_secs: f64,
    /// End timestamp in seconds.
    pub end_secs: f64,
    /// Confidence rating between 0.0 and 1.0.
    pub confidence: f32,
}

impl MarkerInterval {
    /// Creates and validates a new marker interval.
    pub fn new(
        marker_type: MarkerType,
        start_secs: f64,
        end_secs: f64,
        confidence: f32,
    ) -> Result<Self> {
        if start_secs < 0.0 {
            return Err(AiError::InvalidModelInput(
                "Marker start_secs cannot be negative".to_string(),
            ));
        }
        if end_secs <= start_secs {
            return Err(AiError::InvalidModelInput(format!(
                "Marker end_secs ({end_secs}) must be strictly greater than start_secs ({start_secs})"
            )));
        }
        let clamped_conf = confidence.clamp(0.0, 1.0);

        Ok(Self {
            marker_type,
            start_secs,
            end_secs,
            confidence: clamped_conf,
        })
    }

    /// Duration of the marker interval in seconds.
    pub fn duration(&self) -> f64 {
        self.end_secs - self.start_secs
    }

    /// Checks whether a given playback position falls within this marker.
    pub fn contains(&self, position_secs: f64) -> bool {
        position_secs >= self.start_secs && position_secs <= self.end_secs
    }
}

/// Black-frame candidate transition detected in video stream (`blackdetect`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlackFrameTransition {
    /// Timestamp where black frame starts in seconds.
    pub start_secs: f64,
    /// Timestamp where black frame ends in seconds.
    pub end_secs: f64,
    /// Average luminance level (0.0 = total pitch black, 1.0 = full white).
    pub average_luminance: f32,
}

/// Silence candidate interval detected in audio stream (`silencedetect`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SilenceInterval {
    /// Timestamp where silence begins in seconds.
    pub start_secs: f64,
    /// Timestamp where silence ends in seconds.
    pub end_secs: f64,
    /// Audio level in decibels (e.g. -60.0 dB).
    pub volume_db: f32,
}

/// Audio fingerprint representation for cross-episode cross-correlation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioFingerprint {
    /// Audio sample rate in Hz (typically 16000 or 44100).
    pub sample_rate: u32,
    /// Slice interval in seconds per hash bucket.
    pub bucket_duration_secs: f64,
    /// Sequence of audio feature hashes.
    pub hashes: Vec<u32>,
}

impl AudioFingerprint {
    /// Generates audio fingerprint buckets from PCM samples.
    pub fn from_pcm_samples(samples: &[f32], sample_rate: u32, bucket_secs: f64) -> Self {
        let bucket_samples = ((sample_rate as f64) * bucket_secs).max(1.0) as usize;
        let mut hashes = Vec::with_capacity(samples.len() / bucket_samples + 1);

        for chunk in samples.chunks(bucket_samples) {
            // Compute energy and zero-crossing rate as robust audio features
            let energy: f32 = chunk.iter().map(|s| s * s).sum();
            let mut zcr = 0u32;
            for i in 1..chunk.len() {
                if (chunk[i] >= 0.0 && chunk[i - 1] < 0.0)
                    || (chunk[i] < 0.0 && chunk[i - 1] >= 0.0)
                {
                    zcr += 1;
                }
            }

            let mut hasher = blake3::Hasher::new();
            hasher.update(&energy.to_le_bytes());
            hasher.update(&zcr.to_le_bytes());
            let hash_bytes = hasher.finalize();
            let hash_val = u32::from_le_bytes([
                hash_bytes.as_bytes()[0],
                hash_bytes.as_bytes()[1],
                hash_bytes.as_bytes()[2],
                hash_bytes.as_bytes()[3],
            ]);
            hashes.push(hash_val);
        }

        Self {
            sample_rate,
            bucket_duration_secs: bucket_secs,
            hashes,
        }
    }

    /// Computes similarity ratio against another fingerprint.
    pub fn similarity(&self, other: &Self) -> f32 {
        if self.hashes.is_empty() || other.hashes.is_empty() {
            return 0.0;
        }

        let min_len = self.hashes.len().min(other.hashes.len());
        let matches = self
            .hashes
            .iter()
            .zip(other.hashes.iter())
            .take(min_len)
            .filter(|(a, b)| *a == *b)
            .count();

        matches as f32 / min_len as f32
    }
}

/// Episode descriptor with audio fingerprint for multi-episode season analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeasonEpisodeFingerprint {
    /// Episode identifier or file name.
    pub episode_id: String,
    /// Total duration of the episode in seconds.
    pub duration_secs: f64,
    /// Audio fingerprint of the episode.
    pub fingerprint: AudioFingerprint,
}

/// Complete collection of detected markers for a media title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectedMarkers {
    /// File path or media ID if available.
    pub media_path: Option<PathBuf>,
    /// Total duration in seconds.
    pub duration_secs: f64,
    /// Detected marker intervals.
    pub intervals: Vec<MarkerInterval>,
    /// Overall detection confidence score.
    pub confidence: f32,
}

impl DetectedMarkers {
    /// Returns the primary intro marker if detected.
    pub fn intro(&self) -> Option<&MarkerInterval> {
        self.intervals
            .iter()
            .find(|m| m.marker_type == MarkerType::Intro)
    }

    /// Returns the credits marker if detected.
    pub fn credits(&self) -> Option<&MarkerInterval> {
        self.intervals
            .iter()
            .find(|m| m.marker_type == MarkerType::Credits)
    }

    /// Returns recap intervals if any.
    pub fn recaps(&self) -> Vec<&MarkerInterval> {
        self.intervals
            .iter()
            .filter(|m| m.marker_type == MarkerType::Recap)
            .collect()
    }

    /// Converts into core `MediaMarkers` representation.
    pub fn to_media_markers(&self) -> MediaMarkers {
        let intro = self.intro();
        let credits = self.credits();

        MediaMarkers {
            intro_start_secs: intro.map(|i| i.start_secs),
            intro_end_secs: intro.map(|i| i.end_secs),
            credits_start_secs: credits.map(|c| c.start_secs),
            confidence: self.confidence,
        }
    }
}

/// Automated episodic intro and credits marker detector (`FR-ADV-002`, `FR-AI-003`).
pub struct MarkerDetector {
    config: AiConfig,
    playback_active: Arc<AtomicBool>,
}

impl MarkerDetector {
    /// Creates a new marker detector instance.
    pub fn new(config: AiConfig, playback_active: Arc<AtomicBool>) -> Result<Self> {
        config.validate_resource_bounds()?;
        Ok(Self {
            config,
            playback_active,
        })
    }

    /// Checks if AI subsystem is active and not preempted by media playback.
    fn check_preconditions(&self) -> Result<()> {
        if !self.config.enabled || self.config.provider_type == AiProviderType::Disabled {
            return Err(AiError::AiDisabled);
        }

        if self.playback_active.load(Ordering::SeqCst) && self.config.yield_to_playback {
            return Err(AiError::PreemptedByPlayback);
        }

        Ok(())
    }

    /// Detects markers for a single episode based on black frames, silence, and typical broadcast heuristics.
    pub fn detect_single_episode(
        &self,
        media_path: Option<&Path>,
        duration_secs: f64,
        black_frames: &[BlackFrameTransition],
        silences: &[SilenceInterval],
    ) -> Result<DetectedMarkers> {
        self.check_preconditions()?;

        if duration_secs <= 0.0 {
            return Err(AiError::InvalidModelInput(
                "Duration must be strictly positive".to_string(),
            ));
        }

        let mut intervals = Vec::new();
        let mut overall_conf = 0.80f32;

        // Intro Detection Heuristic:
        // Usually located between 0s and 600s (first 10 minutes) for TV episodes.
        // Search for a black frame + silence boundary followed by another black frame ~30s-90s later.
        let intro_candidates: Vec<&BlackFrameTransition> = black_frames
            .iter()
            .filter(|bf| bf.start_secs >= 10.0 && bf.start_secs <= 600.0)
            .collect();

        if intro_candidates.len() >= 2 {
            // Find pair that spans standard intro lengths (between 20s and 120s)
            for i in 0..intro_candidates.len() - 1 {
                let start = intro_candidates[i].end_secs;
                let end = intro_candidates[i + 1].start_secs;
                let length = end - start;

                if (20.0..=120.0).contains(&length) {
                    // Check if there is silence near boundaries
                    let has_silence = silences.iter().any(|s| {
                        (s.start_secs - start).abs() < 3.0 || (s.end_secs - end).abs() < 3.0
                    });

                    let conf = if has_silence { 0.92 } else { 0.85 };
                    if let Ok(interval) = MarkerInterval::new(MarkerType::Intro, start, end, conf) {
                        intervals.push(interval);
                        overall_conf = overall_conf.max(conf);
                        break;
                    }
                }
            }
        }

        // Credits Detection Heuristic:
        // Usually located in the final 10% of the media duration.
        let credits_search_start = duration_secs * 0.85;
        let credits_candidates: Vec<&BlackFrameTransition> = black_frames
            .iter()
            .filter(|bf| bf.start_secs >= credits_search_start && bf.start_secs < duration_secs)
            .collect();

        if let Some(first_credit_bf) = credits_candidates.first() {
            let start = first_credit_bf.start_secs;
            if let Ok(interval) =
                MarkerInterval::new(MarkerType::Credits, start, duration_secs, 0.90)
            {
                intervals.push(interval);
                overall_conf = overall_conf.max(0.90);
            }
        } else {
            // Fallback credits: last 45 seconds or last 5% of duration
            let start = (duration_secs - 45.0).max(duration_secs * 0.95);
            if let Ok(interval) =
                MarkerInterval::new(MarkerType::Credits, start, duration_secs, 0.70)
            {
                intervals.push(interval);
            }
        }

        debug!(
            "Marker detector analyzed episode: duration={}s, found {} markers",
            duration_secs,
            intervals.len()
        );

        Ok(DetectedMarkers {
            media_path: media_path.map(PathBuf::from),
            duration_secs,
            intervals,
            confidence: overall_conf,
        })
    }

    /// Cross-correlates audio fingerprints across multiple TV season episodes to detect opening intro sequence.
    ///
    /// The TV theme song has identical audio features across episodes within the first 15 minutes.
    pub fn detect_cross_season(
        &self,
        episodes: &[SeasonEpisodeFingerprint],
    ) -> Result<Vec<DetectedMarkers>> {
        self.check_preconditions()?;

        if episodes.len() < 2 {
            return Err(AiError::InvalidModelInput(
                "Cross-season detection requires at least 2 episodes".to_string(),
            ));
        }

        let mut results = Vec::with_capacity(episodes.len());

        // Focus on first 15 minutes (900 seconds)
        let max_search_secs = 900.0;

        // Find common repeating audio sequence between episode 0 and episode 1
        let ep0 = &episodes[0];
        let ep1 = &episodes[1];
        let bucket_secs = ep0.fingerprint.bucket_duration_secs.max(0.5);

        let max_buckets = (max_search_secs / bucket_secs) as usize;
        let hashes0 = &ep0.fingerprint.hashes[..ep0.fingerprint.hashes.len().min(max_buckets)];
        let hashes1 = &ep1.fingerprint.hashes[..ep1.fingerprint.hashes.len().min(max_buckets)];

        // Window constraints: between 20s and 120s
        let window_min_buckets = (20.0 / bucket_secs) as usize;
        let window_max_buckets = (120.0 / bucket_secs) as usize;

        let mut best_match: Option<(usize, usize, usize, f32)> = None; // (offset0, offset1, len, score)
        let search_range = (60.0 / bucket_secs) as usize;

        for i in 0..hashes0.len() {
            let j_start = i.saturating_sub(search_range);
            let j_end = (i + search_range).min(hashes1.len().saturating_sub(window_min_buckets));

            for j in j_start..=j_end {
                if hashes0[i] != hashes1[j] {
                    continue;
                }

                // Count matching sequence from (i, j) allowing small noise tolerance
                let max_possible = (hashes0.len() - i)
                    .min(hashes1.len() - j)
                    .min(window_max_buckets);

                let mut k = 0;
                let mut matches = 0;
                let mut consecutive_mismatches = 0;
                while k < max_possible {
                    if hashes0[i + k] == hashes1[j + k] {
                        matches += 1;
                        consecutive_mismatches = 0;
                    } else {
                        consecutive_mismatches += 1;
                        if consecutive_mismatches >= 2 || (matches as f32 / (k + 1) as f32) < 0.85 {
                            break;
                        }
                    }
                    k += 1;
                }

                let match_len = k.saturating_sub(consecutive_mismatches);
                if match_len >= window_min_buckets {
                    let score = matches as f32 / match_len as f32;
                    if score >= 0.85 {
                        let is_better = match best_match {
                            None => true,
                            Some((_, _, prev_len, _)) => match_len > prev_len,
                        };
                        if is_better {
                            best_match = Some((i, j, match_len, score));
                        }
                    }
                }
            }
        }

        for (idx, ep) in episodes.iter().enumerate() {
            let mut intervals = Vec::new();
            let mut confidence = 0.85;

            if let Some((offset0, offset1, win_len, score)) = best_match {
                let start_bucket = if idx == 0 { offset0 } else { offset1 };
                let start_secs = start_bucket as f64 * bucket_secs;
                let end_secs = (start_bucket + win_len) as f64 * bucket_secs;

                if let Ok(intro) =
                    MarkerInterval::new(MarkerType::Intro, start_secs, end_secs, score)
                {
                    intervals.push(intro);
                    confidence = score;
                }
            }

            // Credits heuristic for each episode
            let credits_start = (ep.duration_secs - 45.0).max(ep.duration_secs * 0.95);
            if let Ok(credits) =
                MarkerInterval::new(MarkerType::Credits, credits_start, ep.duration_secs, 0.85)
            {
                intervals.push(credits);
            }

            results.push(DetectedMarkers {
                media_path: Some(PathBuf::from(&ep.episode_id)),
                duration_secs: ep.duration_secs,
                intervals,
                confidence,
            });
        }

        Ok(results)
    }
}
