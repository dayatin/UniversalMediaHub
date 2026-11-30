//! Comprehensive tests for Watch History tracking, Next Up computation,
//! and Two-Phase Bounded Media Indexing with Incremental Scanning & Poison Quarantine
//! (`FR-MED-001`, `FR-MED-004`, `FR-MED-005`, `NFR-RES-002`, `NFR-REL-004`).

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock as TokioRwLock;
use umh_media::{
    DiscoveredCandidate, Episode, MediaCatalog, MediaDomain, MediaProbeConfig, MediaProber,
    MockProbeRunner, PlaybackState, ScannerConfig, ScannerPhase, Season, Series, SeriesStatus,
    WatchHistoryManager, WatchProgress, COMPLETION_THRESHOLD_RATIO, MIN_PROGRESS_RATIO,
    MIN_PROGRESS_SECS,
};

// ---------------------------------------------------------------------------
// 1. Watch History & Playback Progress State Machine Tests (FR-MED-004)
// ---------------------------------------------------------------------------

#[test]
fn test_watch_progress_under_min_threshold_remains_unplayed() {
    // 10s out of 3600s (< 3% and < 30s)
    let (state, ratio) = WatchProgress::calculate_state(10, 3600);
    assert_eq!(state, PlaybackState::Unplayed);
    assert!(ratio < MIN_PROGRESS_RATIO);

    // 0 position
    let (state_zero, _) = WatchProgress::calculate_state(0, 3600);
    assert_eq!(state_zero, PlaybackState::Unplayed);

    // 0 duration
    let (state_nodur, _) = WatchProgress::calculate_state(100, 0);
    assert_eq!(state_nodur, PlaybackState::Unplayed);
}

#[test]
fn test_watch_progress_min_threshold_transitions_to_in_progress() {
    // Exactly 30s out of 3600s (ratio 0.0083 < 3%, but position >= 30s)
    let (state_time, _) = WatchProgress::calculate_state(MIN_PROGRESS_SECS, 3600);
    assert_eq!(state_time, PlaybackState::InProgress);

    // 120s out of 3600s (ratio 3.3% > 3%)
    let (state_ratio, ratio) = WatchProgress::calculate_state(120, 3600);
    assert_eq!(state_ratio, PlaybackState::InProgress);
    assert!(ratio >= MIN_PROGRESS_RATIO);
    assert!(ratio < COMPLETION_THRESHOLD_RATIO);
}

#[test]
fn test_watch_progress_completion_threshold_transitions_to_completed() {
    // 3350s out of 3600s (93% > 92%)
    let (state, ratio) = WatchProgress::calculate_state(3350, 3600);
    assert_eq!(state, PlaybackState::Completed);
    assert!(ratio >= COMPLETION_THRESHOLD_RATIO);

    // 100% position
    let (state_full, ratio_full) = WatchProgress::calculate_state(3600, 3600);
    assert_eq!(state_full, PlaybackState::Completed);
    assert_eq!(ratio_full, 1.0);
}

#[test]
fn test_watch_history_manager_crud_and_play_count() {
    let mgr = WatchHistoryManager::new();
    let profile = "profile-alice";
    let media = "movie-matrix";

    // 1. Initial play in progress
    let p1 = mgr.update_progress(
        profile,
        media,
        500,
        7200,
        Some("tv-living-room"),
        Some(1),
        Some(2),
        true,
        "2026-11-29T10:00:00Z",
    );
    assert_eq!(p1.state, PlaybackState::InProgress);
    assert_eq!(p1.play_count, 0);
    assert_eq!(p1.selected_audio_stream, Some(1));
    assert_eq!(p1.selected_subtitle_stream, Some(2));
    assert!(p1.subtitle_enabled);

    // 2. Resume inquiry
    let fetched = mgr
        .get_progress(profile, media)
        .expect("Record should exist");
    assert_eq!(fetched.position_secs, 500);

    // 3. Reaches completion
    let p2 = mgr.update_progress(
        profile,
        media,
        7000,
        7200,
        Some("tv-living-room"),
        Some(1),
        Some(2),
        true,
        "2026-11-29T12:00:00Z",
    );
    assert_eq!(p2.state, PlaybackState::Completed);
    assert_eq!(p2.play_count, 1);

    // 4. Repeated completion update does not re-increment count
    let p3 = mgr.update_progress(
        profile,
        media,
        7150,
        7200,
        Some("tv-living-room"),
        Some(1),
        Some(2),
        true,
        "2026-11-29T12:05:00Z",
    );
    assert_eq!(p3.play_count, 1);

    // 5. Reset to unplayed
    assert!(mgr.mark_as_unplayed(profile, media));
    assert!(mgr.get_progress(profile, media).is_none());
}

#[test]
fn test_watch_history_manager_continue_watching_sorting() {
    let mgr = WatchHistoryManager::new();
    let profile = "profile-bob";

    // Item 1: Watched earlier
    mgr.update_progress(
        profile,
        "movie-1",
        1000,
        5000,
        None,
        None,
        None,
        false,
        "2026-11-29T08:00:00Z",
    );
    // Item 2: Watched most recently
    mgr.update_progress(
        profile,
        "movie-2",
        2000,
        5000,
        None,
        None,
        None,
        false,
        "2026-11-29T11:00:00Z",
    );
    // Item 3: Completed (must NOT appear in continue watching)
    mgr.update_progress(
        profile,
        "movie-3",
        4900,
        5000,
        None,
        None,
        None,
        false,
        "2026-11-29T12:00:00Z",
    );

    let cw = mgr.get_continue_watching(profile, 10);
    assert_eq!(cw.len(), 2);
    // movie-2 was watched more recently than movie-1
    assert_eq!(cw[0].media_id, "movie-2");
    assert_eq!(cw[1].media_id, "movie-1");
}

fn create_sample_series() -> Series {
    Series {
        id: "series-breaking-bad".to_string(),
        title: "Breaking Bad".to_string(),
        sort_title: "Breaking Bad".to_string(),
        original_title: None,
        first_aired_year: Some(2008),
        overview: None,
        status: SeriesStatus::Ended,
        content_rating: umh_media::ContentRating::TVMA,
        genres: vec![],
        network: Some("AMC".to_string()),
        poster_path: None,
        backdrop_path: None,
        community_rating: Some(9.5),
        seasons: vec![
            Season {
                id: "s1".to_string(),
                series_id: "series-breaking-bad".to_string(),
                season_number: 1,
                title: Some("Season 1".to_string()),
                overview: None,
                poster_path: None,
                episodes: vec![
                    Episode {
                        id: "s01e01".to_string(),
                        series_id: "series-breaking-bad".to_string(),
                        season_number: 1,
                        episode_number: 1,
                        absolute_number: None,
                        title: "Pilot".to_string(),
                        overview: None,
                        air_date: None,
                        duration_secs: 3480,
                        thumbnail_path: None,
                        community_rating: None,
                        versions: vec![],
                    },
                    Episode {
                        id: "s01e02".to_string(),
                        series_id: "series-breaking-bad".to_string(),
                        season_number: 1,
                        episode_number: 2,
                        absolute_number: None,
                        title: "Cat's in the Bag...".to_string(),
                        overview: None,
                        air_date: None,
                        duration_secs: 2880,
                        thumbnail_path: None,
                        community_rating: None,
                        versions: vec![],
                    },
                ],
            },
            Season {
                id: "s2".to_string(),
                series_id: "series-breaking-bad".to_string(),
                season_number: 2,
                title: Some("Season 2".to_string()),
                overview: None,
                poster_path: None,
                episodes: vec![Episode {
                    id: "s02e01".to_string(),
                    series_id: "series-breaking-bad".to_string(),
                    season_number: 2,
                    episode_number: 1,
                    absolute_number: None,
                    title: "Seven Thirty-Seven".to_string(),
                    overview: None,
                    air_date: None,
                    duration_secs: 2820,
                    thumbnail_path: None,
                    community_rating: None,
                    versions: vec![],
                }],
            },
        ],
    }
}

#[test]
fn test_compute_next_up_episode_progression() {
    let mgr = WatchHistoryManager::new();
    let series = create_sample_series();
    let profile = "profile-charlie";

    // 1. Unwatched series: Next Up is S01E01
    let next1 = mgr
        .compute_next_up_episode(profile, &series)
        .expect("Should recommend S01E01");
    assert_eq!(next1.episode.id, "s01e01");
    assert!(!next1.is_resume);

    // 2. S01E01 partially watched: Next Up is S01E01 with is_resume = true
    mgr.update_progress(
        profile,
        "s01e01",
        1200,
        3480,
        None,
        None,
        None,
        false,
        "2026-11-29T10:00:00Z",
    );
    let next2 = mgr
        .compute_next_up_episode(profile, &series)
        .expect("Should resume S01E01");
    assert_eq!(next2.episode.id, "s01e01");
    assert!(next2.is_resume);
    assert_eq!(next2.resume_position_secs, 1200);

    // 3. S01E01 completed: Next Up progresses to S01E02
    mgr.mark_as_completed(profile, "s01e01", 3480, "2026-11-29T11:00:00Z");
    let next3 = mgr
        .compute_next_up_episode(profile, &series)
        .expect("Should advance to S01E02");
    assert_eq!(next3.episode.id, "s01e02");
    assert!(!next3.is_resume);

    // 4. S01E02 completed: Next Up crosses season boundary to S02E01
    mgr.mark_as_completed(profile, "s01e02", 2880, "2026-11-29T12:00:00Z");
    let next4 = mgr
        .compute_next_up_episode(profile, &series)
        .expect("Should rollover to S02E01");
    assert_eq!(next4.episode.id, "s02e01");
    assert!(!next4.is_resume);

    // 5. S02E01 completed: Series completely finished -> returns None
    mgr.mark_as_completed(profile, "s02e01", 2820, "2026-11-29T13:00:00Z");
    assert!(mgr.compute_next_up_episode(profile, &series).is_none());
}

// ---------------------------------------------------------------------------
// 2. Media Scanner Pipeline Tests (FR-MED-001, FR-MED-005, NFR-RES-002, NFR-REL-004)
// ---------------------------------------------------------------------------

const SAMPLE_MKV_JSON: &str = r#"{
    "format": {
        "format_name": "matroska,webm",
        "format_long_name": "Matroska / WebM",
        "duration": "7200.000000",
        "size": "5000000000",
        "bit_rate": "5555555",
        "tags": { "title": "Inception" }
    },
    "streams": [
        {
            "index": 0,
            "codec_name": "hevc",
            "codec_type": "video",
            "width": 3840,
            "height": 2160,
            "r_frame_rate": "24/1",
            "pix_fmt": "yuv420p10le",
            "color_space": "bt2020nc",
            "color_transfer": "smpte2084",
            "color_primaries": "bt2020"
        },
        {
            "index": 1,
            "codec_name": "ac3",
            "codec_type": "audio",
            "channels": 6,
            "channel_layout": "5.1(side)",
            "sample_rate": "48000"
        }
    ]
}"#;

const SAMPLE_1080P_JSON: &str = r#"{
    "format": {
        "format_name": "matroska,webm",
        "duration": "7200.000000",
        "size": "2000000000",
        "tags": { "title": "Inception" }
    },
    "streams": [
        {
            "index": 0,
            "codec_name": "h264",
            "codec_type": "video",
            "width": 1920,
            "height": 1080,
            "r_frame_rate": "24/1",
            "pix_fmt": "yuv420p"
        }
    ]
}"#;

#[tokio::test]
async fn test_scanner_two_phase_happy_path() {
    let mut mock_runner = MockProbeRunner::new();
    mock_runner.register_response("G:/media/Inception (2010).mkv", SAMPLE_MKV_JSON.as_bytes());

    let prober = Arc::new(MediaProber::with_runner(
        MediaProbeConfig::default(),
        Arc::new(mock_runner),
    ));
    let catalog = Arc::new(TokioRwLock::new(MediaCatalog::new()));

    let scanner = umh_media::MediaScanner::new(ScannerConfig::default(), prober, catalog.clone());

    let candidates = vec![DiscoveredCandidate {
        file_path: "G:/media/Inception (2010).mkv".to_string(),
        file_id: "file-inception".to_string(),
        size_bytes: 5_000_000_000,
        modified_timestamp: 1700000000,
        domain: MediaDomain::Movie,
        file_extension: "mkv".to_string(),
    }];

    let progress = scanner
        .scan_candidates(candidates, HashMap::new(), HashMap::new())
        .await
        .expect("Scan should succeed");

    assert_eq!(progress.phase, ScannerPhase::Completed);
    assert_eq!(progress.total_discovered, 1);
    assert_eq!(progress.total_probed, 1);
    assert_eq!(progress.total_skipped, 0);
    assert_eq!(progress.total_quarantined, 0);

    let cat = catalog.read().await;
    assert_eq!(cat.all_movies().len(), 1);
    assert_eq!(cat.all_movies()[0].title, "Inception");
}

#[tokio::test]
async fn test_scanner_incremental_scanning_bypasses_unchanged_files() {
    let mut mock_runner = MockProbeRunner::new();
    mock_runner.register_response("G:/media/Movie1.mkv", SAMPLE_MKV_JSON.as_bytes());
    mock_runner.register_response("G:/media/Movie2.mkv", SAMPLE_1080P_JSON.as_bytes());

    let prober = Arc::new(MediaProber::with_runner(
        MediaProbeConfig::default(),
        Arc::new(mock_runner),
    ));
    let catalog = Arc::new(TokioRwLock::new(MediaCatalog::new()));

    let scanner = umh_media::MediaScanner::new(
        ScannerConfig {
            incremental: true,
            ..Default::default()
        },
        prober,
        catalog.clone(),
    );

    let candidates_run1 = vec![
        DiscoveredCandidate {
            file_path: "G:/media/Movie1.mkv".to_string(),
            file_id: "file-1".to_string(),
            size_bytes: 5_000_000_000,
            modified_timestamp: 1700000000,
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
        DiscoveredCandidate {
            file_path: "G:/media/Movie2.mkv".to_string(),
            file_id: "file-2".to_string(),
            size_bytes: 2_000_000_000,
            modified_timestamp: 1700000000,
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
    ];

    // First scan: both are probed
    let p1 = scanner
        .scan_candidates(candidates_run1.clone(), HashMap::new(), HashMap::new())
        .await
        .unwrap();
    assert_eq!(p1.total_probed, 2);
    assert_eq!(p1.total_skipped, 0);

    // Second scan with identical size and timestamp: both skipped!
    let p2 = scanner
        .scan_candidates(candidates_run1, HashMap::new(), HashMap::new())
        .await
        .unwrap();
    assert_eq!(p2.total_probed, 0);
    assert_eq!(p2.total_skipped, 2);

    // Third scan: Movie2 timestamp modified -> only Movie2 is re-probed!
    let candidates_run3 = vec![
        DiscoveredCandidate {
            file_path: "G:/media/Movie1.mkv".to_string(),
            file_id: "file-1".to_string(),
            size_bytes: 5_000_000_000,
            modified_timestamp: 1700000000, // unchanged
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
        DiscoveredCandidate {
            file_path: "G:/media/Movie2.mkv".to_string(),
            file_id: "file-2".to_string(),
            size_bytes: 2_000_000_000,
            modified_timestamp: 1700005000, // modified!
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
    ];

    let p3 = scanner
        .scan_candidates(candidates_run3, HashMap::new(), HashMap::new())
        .await
        .unwrap();
    assert_eq!(p3.total_probed, 1);
    assert_eq!(p3.total_skipped, 1);
}

#[tokio::test]
async fn test_scanner_poison_file_quarantine_sla() {
    let mut mock_runner = MockProbeRunner::new();
    mock_runner.register_response("G:/media/GoodMovie1.mkv", SAMPLE_MKV_JSON.as_bytes());
    // Poison file triggers simulated 10s timeout
    mock_runner.register_timeout("G:/media/HungPoisonFile.mkv");
    // Corrupted file triggers malformed JSON
    mock_runner.register_response("G:/media/CorruptedFile.mkv", b"{ corrupt_json".to_vec());
    let sample_movie2 = SAMPLE_1080P_JSON.replace("Inception", "Interstellar");
    mock_runner.register_response("G:/media/GoodMovie2.mkv", sample_movie2.as_bytes());

    let prober = Arc::new(MediaProber::with_runner(
        MediaProbeConfig::default(),
        Arc::new(mock_runner),
    ));
    let catalog = Arc::new(TokioRwLock::new(MediaCatalog::new()));

    let scanner = umh_media::MediaScanner::new(ScannerConfig::default(), prober, catalog.clone());

    let candidates = vec![
        DiscoveredCandidate {
            file_path: "G:/media/GoodMovie1.mkv".to_string(),
            file_id: "file-good-1".to_string(),
            size_bytes: 5_000_000_000,
            modified_timestamp: 1700000000,
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
        DiscoveredCandidate {
            file_path: "G:/media/HungPoisonFile.mkv".to_string(),
            file_id: "file-poison".to_string(),
            size_bytes: 1_000_000,
            modified_timestamp: 1700000000,
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
        DiscoveredCandidate {
            file_path: "G:/media/CorruptedFile.mkv".to_string(),
            file_id: "file-corrupt".to_string(),
            size_bytes: 500_000,
            modified_timestamp: 1700000000,
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
        DiscoveredCandidate {
            file_path: "G:/media/GoodMovie2.mkv".to_string(),
            file_id: "file-good-2".to_string(),
            size_bytes: 2_000_000_000,
            modified_timestamp: 1700000000,
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
    ];

    let progress = scanner
        .scan_candidates(candidates, HashMap::new(), HashMap::new())
        .await
        .expect("Scanner should isolate errors without crashing");

    assert_eq!(progress.phase, ScannerPhase::Completed);
    // 2 good files probed successfully
    assert_eq!(progress.total_probed, 2);
    // 2 bad files quarantined without aborting the scan (NFR-REL-004)
    assert_eq!(progress.total_quarantined, 2);
    assert_eq!(progress.quarantined.len(), 2);

    let q_paths: Vec<_> = progress
        .quarantined
        .iter()
        .map(|q| q.file_path.as_str())
        .collect();
    assert!(q_paths.contains(&"G:/media/HungPoisonFile.mkv"));
    assert!(q_paths.contains(&"G:/media/CorruptedFile.mkv"));

    // Good movies are safely cataloged
    let cat = catalog.read().await;
    assert_eq!(cat.all_movies().len(), 2);
}

#[tokio::test]
async fn test_scanner_multi_version_consolidation() {
    let mut mock_runner = MockProbeRunner::new();
    mock_runner.register_response(
        "G:/media/Gladiator (2000)/Gladiator (2000) [4K].mkv",
        SAMPLE_MKV_JSON.as_bytes(),
    );
    mock_runner.register_response(
        "G:/media/Gladiator (2000)/Gladiator (2000) [1080p].mkv",
        SAMPLE_1080P_JSON.as_bytes(),
    );

    let prober = Arc::new(MediaProber::with_runner(
        MediaProbeConfig::default(),
        Arc::new(mock_runner),
    ));
    let catalog = Arc::new(TokioRwLock::new(MediaCatalog::new()));

    let scanner = umh_media::MediaScanner::new(ScannerConfig::default(), prober, catalog.clone());

    let candidates = vec![
        DiscoveredCandidate {
            file_path: "G:/media/Gladiator (2000)/Gladiator (2000) [4K].mkv".to_string(),
            file_id: "file-gladiator-4k".to_string(),
            size_bytes: 5_000_000_000,
            modified_timestamp: 1700000000,
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
        DiscoveredCandidate {
            file_path: "G:/media/Gladiator (2000)/Gladiator (2000) [1080p].mkv".to_string(),
            file_id: "file-gladiator-1080p".to_string(),
            size_bytes: 2_000_000_000,
            modified_timestamp: 1700000000,
            domain: MediaDomain::Movie,
            file_extension: "mkv".to_string(),
        },
    ];

    let progress = scanner
        .scan_candidates(candidates, HashMap::new(), HashMap::new())
        .await
        .unwrap();

    assert_eq!(progress.total_probed, 2);

    let cat = catalog.read().await;
    // Consolidated into 1 Movie entry with 2 playback versions (FR-MED-005)
    let movies = cat.all_movies();
    assert_eq!(movies.len(), 1);
    assert_eq!(movies[0].title, "Inception");
    assert_eq!(movies[0].versions.len(), 2);
    // Versions sorted descending by quality (4K first, then 1080p)
    assert_eq!(
        movies[0].versions[0].resolution,
        umh_media::ResolutionLabel::Res2160p_4K
    );
    assert_eq!(
        movies[0].versions[1].resolution,
        umh_media::ResolutionLabel::Res1080p
    );
}

#[tokio::test]
async fn test_scanner_cancellation_support() {
    let mock_runner = MockProbeRunner::new();
    let prober = Arc::new(MediaProber::with_runner(
        MediaProbeConfig::default(),
        Arc::new(mock_runner),
    ));
    let catalog = Arc::new(TokioRwLock::new(MediaCatalog::new()));

    let scanner = umh_media::MediaScanner::new(ScannerConfig::default(), prober, catalog.clone());

    // Cancel before running
    scanner.cancel();

    let candidates = vec![DiscoveredCandidate {
        file_path: "G:/media/Movie.mkv".to_string(),
        file_id: "file-1".to_string(),
        size_bytes: 1_000,
        modified_timestamp: 1700000000,
        domain: MediaDomain::Movie,
        file_extension: "mkv".to_string(),
    }];

    let progress = scanner
        .scan_candidates(candidates, HashMap::new(), HashMap::new())
        .await
        .unwrap();

    assert_eq!(progress.phase, ScannerPhase::Cancelled);
    assert_eq!(progress.total_probed, 0);
}
