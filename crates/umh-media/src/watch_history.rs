//! Watch history, playback progress tracking, and Next Up engine (`FR-MED-004`).
//!
//! Enforces deterministic playback state transitions:
//! - $\le 3\%$ or 30s: `Unplayed` (prevents brief previews from cluttering "Continue Watching").
//! - $3\% < \text{progress} < 92\%$: `InProgress` (eligible for "Continue Watching").
//! - $\ge 92\%$: `Completed` (triggers automatic play count increment and "Next Up" episode calculation).

#![forbid(unsafe_code)]

use crate::models::{Episode, Series};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::RwLock;

/// Minimum progress percentage (3%) required to mark content as in-progress.
pub const MIN_PROGRESS_RATIO: f32 = 0.03;

/// Minimum playback seconds (30s) required to mark content as in-progress.
pub const MIN_PROGRESS_SECS: u32 = 30;

/// Completion percentage threshold (92%) transitioning content to completed.
pub const COMPLETION_THRESHOLD_RATIO: f32 = 0.92;

/// Playback progress state for a media item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaybackState {
    /// Item has not been started or was played below the 3%/30s threshold.
    Unplayed,
    /// Item is partially watched and appears in "Continue Watching".
    InProgress,
    /// Item was watched past the 92% completion threshold or explicitly marked finished.
    Completed,
}

impl PlaybackState {
    /// UI display label.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unplayed => "Unplayed",
            Self::InProgress => "InProgress",
            Self::Completed => "Completed",
        }
    }
}

/// Detailed playback progress record for a single user/profile and media item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchProgress {
    /// Target media identifier (movie ID or episode ID).
    pub media_id: String,
    /// User profile identifier.
    pub profile_id: String,
    /// Current playback position in seconds.
    pub position_secs: u32,
    /// Total duration of media item in seconds.
    pub duration_secs: u32,
    /// Calculated playback state.
    pub state: PlaybackState,
    /// Percentage watched (0.0 to 1.0).
    pub progress_ratio: f32,
    /// Number of times this media item was completed.
    pub play_count: u32,
    /// RFC 3339 timestamp of the most recent playback update.
    pub last_played_at: String,
    /// Enrolled device identifier where playback occurred.
    pub device_id: Option<String>,
    /// Preferred audio stream index in container.
    pub selected_audio_stream: Option<u32>,
    /// Preferred subtitle stream index in container.
    pub selected_subtitle_stream: Option<u32>,
    /// Whether subtitles were enabled during playback.
    pub subtitle_enabled: bool,
}

impl WatchProgress {
    /// Evaluates playback state given position and duration.
    pub fn calculate_state(position_secs: u32, duration_secs: u32) -> (PlaybackState, f32) {
        if duration_secs == 0 || position_secs == 0 {
            return (PlaybackState::Unplayed, 0.0);
        }

        let ratio = (position_secs as f32 / duration_secs as f32).clamp(0.0, 1.0);

        if ratio >= COMPLETION_THRESHOLD_RATIO {
            (PlaybackState::Completed, ratio)
        } else if ratio >= MIN_PROGRESS_RATIO || position_secs >= MIN_PROGRESS_SECS {
            (PlaybackState::InProgress, ratio)
        } else {
            (PlaybackState::Unplayed, ratio)
        }
    }
}

/// Evaluated "Next Up" or "Continue Watching" recommendation for an episodic series.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextUpEpisode {
    /// Parent series identifier.
    pub series_id: String,
    /// Recommended episode record.
    pub episode: Episode,
    /// Whether this episode is already in-progress (resume) or unplayed (next in queue).
    pub is_resume: bool,
    /// Resume position in seconds if in-progress.
    pub resume_position_secs: u32,
}

/// Thread-safe watch history and resume state manager (`FR-MED-004`).
#[derive(Debug, Default)]
pub struct WatchHistoryManager {
    /// Progress records keyed by `(profile_id, media_id)`.
    records: RwLock<HashMap<(String, String), WatchProgress>>,
}

impl WatchHistoryManager {
    /// Creates a new empty watch history manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records or updates playback progress for a profile and media item.
    #[allow(clippy::too_many_arguments)]
    pub fn update_progress(
        &self,
        profile_id: &str,
        media_id: &str,
        position_secs: u32,
        duration_secs: u32,
        device_id: Option<&str>,
        audio_stream: Option<u32>,
        subtitle_stream: Option<u32>,
        subtitle_enabled: bool,
        timestamp: &str,
    ) -> WatchProgress {
        let (state, progress_ratio) = WatchProgress::calculate_state(position_secs, duration_secs);
        let key = (profile_id.to_string(), media_id.to_string());

        let mut lock = self
            .records
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let existing = lock.get(&key);
        let previous_state = existing.map(|e| e.state).unwrap_or(PlaybackState::Unplayed);
        let mut play_count = existing.map(|e| e.play_count).unwrap_or(0);

        // Increment play count upon first transitioning into Completed
        if state == PlaybackState::Completed && previous_state != PlaybackState::Completed {
            play_count = play_count.saturating_add(1);
        }

        let record = WatchProgress {
            media_id: media_id.to_string(),
            profile_id: profile_id.to_string(),
            position_secs,
            duration_secs,
            state,
            progress_ratio,
            play_count,
            last_played_at: timestamp.to_string(),
            device_id: device_id.map(|s| s.to_string()),
            selected_audio_stream: audio_stream,
            selected_subtitle_stream: subtitle_stream,
            subtitle_enabled,
        };

        lock.insert(key, record.clone());
        record
    }

    /// Fetches progress record for a specific profile and media item.
    pub fn get_progress(&self, profile_id: &str, media_id: &str) -> Option<WatchProgress> {
        let lock = self
            .records
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        lock.get(&(profile_id.to_string(), media_id.to_string()))
            .cloned()
    }

    /// Explicitly marks a media item as completed.
    pub fn mark_as_completed(
        &self,
        profile_id: &str,
        media_id: &str,
        duration_secs: u32,
        timestamp: &str,
    ) -> WatchProgress {
        let key = (profile_id.to_string(), media_id.to_string());
        let mut lock = self
            .records
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let mut play_count = lock.get(&key).map(|e| e.play_count).unwrap_or(0);
        play_count = play_count.saturating_add(1);

        let record = WatchProgress {
            media_id: media_id.to_string(),
            profile_id: profile_id.to_string(),
            position_secs: duration_secs,
            duration_secs,
            state: PlaybackState::Completed,
            progress_ratio: 1.0,
            play_count,
            last_played_at: timestamp.to_string(),
            device_id: None,
            selected_audio_stream: None,
            selected_subtitle_stream: None,
            subtitle_enabled: false,
        };

        lock.insert(key, record.clone());
        record
    }

    /// Resets a media item back to unplayed.
    pub fn mark_as_unplayed(&self, profile_id: &str, media_id: &str) -> bool {
        let key = (profile_id.to_string(), media_id.to_string());
        let mut lock = self
            .records
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        lock.remove(&key).is_some()
    }

    /// Retrieves all watch progress records for a profile, sorted by most recently played.
    pub fn get_profile_history(&self, profile_id: &str) -> Vec<WatchProgress> {
        let lock = self
            .records
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut records: Vec<WatchProgress> = lock
            .values()
            .filter(|p| p.profile_id == profile_id)
            .cloned()
            .collect();
        records.sort_by(|a, b| b.last_played_at.cmp(&a.last_played_at));
        records
    }

    /// Retrieves all in-progress items for a profile, sorted by most recently played.
    pub fn get_continue_watching(&self, profile_id: &str, limit: usize) -> Vec<WatchProgress> {
        let lock = self
            .records
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut in_progress: Vec<WatchProgress> = lock
            .values()
            .filter(|p| p.profile_id == profile_id && p.state == PlaybackState::InProgress)
            .cloned()
            .collect();

        in_progress.sort_by(|a, b| b.last_played_at.cmp(&a.last_played_at));
        if in_progress.len() > limit {
            in_progress.truncate(limit);
        }
        in_progress
    }

    /// Evaluates the "Next Up" episode for an episodic TV series.
    ///
    /// Algorithm:
    /// 1. If any episode in the series is currently `InProgress`, return it as resume target.
    /// 2. Otherwise, find the latest `Completed` episode; the next episode in sequential order
    ///    (same season next episode, or next season episode 1) becomes Next Up.
    /// 3. If no episodes have been started, the earliest episode (Season 1 Episode 1) is Next Up.
    /// 4. If all episodes are completed, returns `None`.
    pub fn compute_next_up_episode(
        &self,
        profile_id: &str,
        series: &Series,
    ) -> Option<NextUpEpisode> {
        // Collect all episodes sorted in canonical chronological order
        let mut all_episodes: Vec<&Episode> = Vec::new();
        let mut sorted_seasons = series.seasons.clone();
        sorted_seasons.sort_by_key(|s| s.season_number);

        for season in &sorted_seasons {
            // Ignore Specials (Season 0) for standard Next Up progression unless only specials exist
            let mut eps = season.episodes.clone();
            eps.sort_by_key(|e| e.episode_number);
            all_episodes.extend(season.episodes.iter());
        }

        if all_episodes.is_empty() {
            return None;
        }

        // 1. Check for any in-progress episode
        for ep in &all_episodes {
            if let Some(prog) = self.get_progress(profile_id, &ep.id) {
                if prog.state == PlaybackState::InProgress {
                    return Some(NextUpEpisode {
                        series_id: series.id.clone(),
                        episode: (*ep).clone(),
                        is_resume: true,
                        resume_position_secs: prog.position_secs,
                    });
                }
            }
        }

        // 2. Find highest completed episode index
        let mut last_completed_idx: Option<usize> = None;
        for (idx, ep) in all_episodes.iter().enumerate() {
            if let Some(prog) = self.get_progress(profile_id, &ep.id) {
                if prog.state == PlaybackState::Completed {
                    last_completed_idx = Some(idx);
                }
            }
        }

        if let Some(last_idx) = last_completed_idx {
            // If next episode exists, it is Next Up
            if last_idx + 1 < all_episodes.len() {
                return Some(NextUpEpisode {
                    series_id: series.id.clone(),
                    episode: (*all_episodes[last_idx + 1]).clone(),
                    is_resume: false,
                    resume_position_secs: 0,
                });
            }
            // All episodes completed
            return None;
        }

        // 3. No episodes watched: return first episode (prefer Season >= 1 if present)
        let first_regular = all_episodes
            .iter()
            .find(|e| e.season_number > 0)
            .copied()
            .or_else(|| all_episodes.first().copied())?;

        Some(NextUpEpisode {
            series_id: series.id.clone(),
            episode: first_regular.clone(),
            is_resume: false,
            resume_position_secs: 0,
        })
    }

    /// Hydrates watch history records from durable SQLite persistence on boot.
    pub fn hydrate_records(&self, records: Vec<WatchProgress>) {
        let mut lock = self
            .records
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for rec in records {
            let key = (rec.profile_id.clone(), rec.media_id.clone());
            lock.insert(key, rec);
        }
    }

    /// Returns a snapshot of all watch progress records across profiles.
    pub fn export_records(&self) -> Vec<WatchProgress> {
        let lock = self
            .records
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        lock.values().cloned().collect()
    }
}
