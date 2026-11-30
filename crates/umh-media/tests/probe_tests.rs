//! Integration and fuzzing tests for subprocess-isolated FFprobe media probing.
//!
//! Governed by: FR-MED-001, NFR-REL-004, ADR-007, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use umh_media::{
    parse_probe_json, AudioChannels, AudioCodec, HdrFormat, MediaError, MediaProbeConfig,
    MediaProber, MockProbeRunner, ResolutionLabel, SubtitleCodec,
};

/// Canned real-world FFprobe JSON output for a 4K UHD HDR10 film with multiple audio/subtitle tracks and chapters.
const SAMPLE_4K_HDR10_PROBE_JSON: &[u8] = br#"{
    "format": {
        "filename": "/media/movies/Interstellar.2014.2160p.UHD.HDR.mkv",
        "nb_streams": 5,
        "nb_programs": 0,
        "format_name": "matroska,webm",
        "format_long_name": "Matroska / WebM",
        "start_time": "0.000000",
        "duration": "10143.200000",
        "size": "26843545600",
        "bit_rate": "21171800",
        "probe_score": 100,
        "tags": {
            "title": "Interstellar (2014)",
            "encoder": "libebml v1.4.2 + libmatroska v1.6.4",
            "creation_time": "2021-04-12T18:23:45.000000Z"
        }
    },
    "streams": [
        {
            "index": 0,
            "codec_name": "hevc",
            "codec_long_name": "H.265 / HEVC (High Efficiency Video Coding)",
            "profile": "Main 10",
            "codec_type": "video",
            "codec_tag_string": "[0][0][0][0]",
            "width": 3840,
            "height": 2160,
            "coded_width": 3840,
            "coded_height": 2160,
            "display_aspect_ratio": "16:9",
            "pix_fmt": "yuv420p10le",
            "level": 150,
            "color_range": "tv",
            "color_space": "bt2020nc",
            "color_transfer": "smpte2084",
            "color_primaries": "bt2020",
            "r_frame_rate": "24000/1001",
            "avg_frame_rate": "24000/1001",
            "bits_per_raw_sample": "10",
            "bit_rate": "18500000",
            "duration": "10143.200000",
            "disposition": {
                "default": 1,
                "forced": 0
            },
            "tags": {
                "language": "eng",
                "BPS": "18500000"
            }
        },
        {
            "index": 1,
            "codec_name": "truehd",
            "codec_long_name": "Dolby TrueHD",
            "codec_type": "audio",
            "sample_fmt": "s24",
            "sample_rate": "48000",
            "channels": 8,
            "channel_layout": "7.1",
            "bits_per_sample": 24,
            "bit_rate": "3800000",
            "disposition": {
                "default": 1,
                "forced": 0
            },
            "tags": {
                "language": "eng",
                "title": "English TrueHD Atmos 7.1"
            }
        },
        {
            "index": 2,
            "codec_name": "ac3",
            "codec_long_name": "ATSC A/52A (AC-3)",
            "codec_type": "audio",
            "sample_fmt": "fltp",
            "sample_rate": "48000",
            "channels": 6,
            "channel_layout": "5.1(side)",
            "bit_rate": "640000",
            "disposition": {
                "default": 0,
                "forced": 0
            },
            "tags": {
                "language": "spa",
                "title": "Spanish AC-3 5.1"
            }
        },
        {
            "index": 3,
            "codec_name": "subrip",
            "codec_long_name": "SubRip subtitle",
            "codec_type": "subtitle",
            "disposition": {
                "default": 1,
                "forced": 0,
                "hearing_impaired": 1
            },
            "tags": {
                "language": "eng",
                "title": "English SDH"
            }
        },
        {
            "index": 4,
            "codec_name": "hdmv_pgs_subtitle",
            "codec_long_name": "HDMV Presentation Graphic Stream subtitles",
            "codec_type": "subtitle",
            "disposition": {
                "default": 0,
                "forced": 1
            },
            "tags": {
                "language": "eng",
                "title": "English Forced"
            }
        }
    ],
    "chapters": [
        {
            "id": 0,
            "time_base": "1/1000000000",
            "start": 0,
            "start_time": "0.000000",
            "end": 642000000000,
            "end_time": "642.000000",
            "tags": {
                "title": "Chapter 01"
            }
        },
        {
            "id": 1,
            "time_base": "1/1000000000",
            "start": 642000000000,
            "start_time": "642.000000",
            "end": 1420000000000,
            "end_time": "1420.000000",
            "tags": {
                "title": "Chapter 02"
            }
        }
    ]
}"#;

/// Canned probe JSON for an MP3 audio track.
const SAMPLE_MP3_AUDIO_PROBE_JSON: &[u8] = br#"{
    "format": {
        "filename": "/media/music/Daft_Punk_Get_Lucky.mp3",
        "nb_streams": 1,
        "format_name": "mp3",
        "format_long_name": "MP2/3 (MPEG audio layer 2/3)",
        "duration": "248.500000",
        "size": "9940000",
        "bit_rate": "320000",
        "tags": {
            "title": "Get Lucky",
            "artist": "Daft Punk ft. Pharrell Williams",
            "album": "Random Access Memories",
            "date": "2013"
        }
    },
    "streams": [
        {
            "index": 0,
            "codec_name": "mp3",
            "codec_long_name": "MP3 (MPEG audio layer 3)",
            "codec_type": "audio",
            "sample_rate": "44100",
            "channels": 2,
            "channel_layout": "stereo",
            "bit_rate": "320000",
            "disposition": {
                "default": 1
            }
        }
    ]
}"#;

#[test]
fn test_parse_4k_hdr10_probe_json() {
    let result =
        parse_probe_json(SAMPLE_4K_HDR10_PROBE_JSON).expect("Probe JSON should parse cleanly");

    // Container checks
    assert_eq!(result.container.format_name, "matroska,webm");
    assert_eq!(result.container.duration_secs, 10143.2);
    assert_eq!(result.container.size_bytes, 26843545600);
    assert_eq!(result.container.bitrate_kbps, Some(21171));
    assert_eq!(
        result.container.tags.get("title").map(|s| s.as_str()),
        Some("Interstellar (2014)")
    );

    // Video stream checks
    assert_eq!(result.video_streams.len(), 1);
    let video = &result.video_streams[0];
    assert_eq!(video.codec_name, "hevc");
    assert_eq!(video.width, 3840);
    assert_eq!(video.height, 2160);
    assert_eq!(video.hdr, HdrFormat::Hdr10);
    assert_eq!(video.bit_depth, 10);
    assert!((video.frame_rate - 23.976).abs() < 0.01);
    assert_eq!(video.bitrate_kbps, Some(18500));

    // Audio streams check
    assert_eq!(result.audio_streams.len(), 2);
    let truehd = &result.audio_streams[0];
    assert_eq!(truehd.codec, AudioCodec::TrueHd);
    assert_eq!(truehd.channels, AudioChannels::Surround71);
    assert_eq!(truehd.sample_rate_hz, 48000);
    assert!(truehd.is_default);
    assert_eq!(truehd.language.as_deref(), Some("eng"));

    let ac3 = &result.audio_streams[1];
    assert_eq!(ac3.codec, AudioCodec::Ac3);
    assert_eq!(ac3.channels, AudioChannels::Surround51);
    assert!(!ac3.is_default);
    assert_eq!(ac3.language.as_deref(), Some("spa"));

    // Subtitle streams check
    assert_eq!(result.subtitle_streams.len(), 2);
    let srt = &result.subtitle_streams[0];
    assert_eq!(srt.codec, SubtitleCodec::SubRip);
    assert!(srt.is_sdh);
    assert!(!srt.is_forced);

    let pgs = &result.subtitle_streams[1];
    assert_eq!(pgs.codec, SubtitleCodec::Pgs);
    assert!(pgs.is_forced);

    // Chapters check
    assert_eq!(result.chapters.len(), 2);
    assert_eq!(result.chapters[0].title.as_deref(), Some("Chapter 01"));
    assert_eq!(result.chapters[0].end_secs, 642.0);

    // Conversion to MediaVersion
    let version = result
        .to_media_version("ver_01", "file_interstellar", "host_nas", Some("IMAX"))
        .expect("Should convert to media version");
    assert_eq!(version.resolution, ResolutionLabel::Res2160p_4K);
    assert_eq!(version.width, 3840);
    assert_eq!(version.height, 2160);
    assert_eq!(version.video_codec, "hevc");
    assert_eq!(version.hdr, HdrFormat::Hdr10);
    assert_eq!(version.edition.as_deref(), Some("IMAX"));
    assert_eq!(version.audio_streams.len(), 2);
    assert_eq!(version.subtitle_streams.len(), 2);
}

#[test]
fn test_parse_audio_only_probe_json() {
    let result = parse_probe_json(SAMPLE_MP3_AUDIO_PROBE_JSON).expect("MP3 probe should parse");

    assert_eq!(result.container.format_name, "mp3");
    assert_eq!(result.video_streams.len(), 0);
    assert_eq!(result.audio_streams.len(), 1);

    let track = &result.audio_streams[0];
    assert_eq!(track.codec, AudioCodec::Mp3);
    assert_eq!(track.channels, AudioChannels::Stereo);
    assert_eq!(track.sample_rate_hz, 44100);
    assert_eq!(track.bitrate_kbps, Some(320));

    // Converting audio-only container returns None for video-specific MediaVersion
    assert!(result.to_media_version("v1", "f1", "h1", None).is_none());
}

#[test]
fn test_malformed_and_truncated_json_safety() {
    // Truncated JSON
    let truncated = b"{\"format\": {\"duration\": \"120.0\"";
    assert!(parse_probe_json(truncated).is_err());

    // Missing format block
    let missing_format = b"{\"streams\": []}";
    let err = parse_probe_json(missing_format).unwrap_err();
    assert!(matches!(err, MediaError::MalformedProbeOutput(_)));

    // Empty buffer
    assert!(parse_probe_json(b"").is_err());

    // Random non-JSON noise
    let noise = vec![0xFF; 256];
    assert!(parse_probe_json(&noise).is_err());
}

#[tokio::test]
async fn test_media_prober_mock_runner_happy_path() {
    let mut mock_runner = MockProbeRunner::new();
    let sample_path = PathBuf::from("/media/movies/Interstellar.2014.2160p.mkv");
    mock_runner.register_response(&sample_path, SAMPLE_4K_HDR10_PROBE_JSON);

    let config = MediaProbeConfig {
        ffprobe_path: PathBuf::from("mock_ffprobe"),
        timeout: Duration::from_secs(5),
        max_output_bytes: 1024 * 1024,
    };

    let prober = MediaProber::with_runner(config, Arc::new(mock_runner));
    let result = prober
        .probe_file(&sample_path)
        .await
        .expect("Probing should succeed");

    assert_eq!(result.container.format_name, "matroska,webm");
    assert_eq!(result.video_streams.len(), 1);
    assert_eq!(result.video_streams[0].width, 3840);
}

#[tokio::test]
async fn test_media_prober_timeout_quarantine_sla() {
    let mut mock_runner = MockProbeRunner::new();
    let poison_path = PathBuf::from("/media/corrupted/hung_file.mkv");
    // Register file as timing out (simulating hung FFprobe process)
    mock_runner.register_timeout(&poison_path);

    let config = MediaProbeConfig {
        ffprobe_path: PathBuf::from("mock_ffprobe"),
        timeout: Duration::from_secs(10), // 10s per NFR-REL-004
        max_output_bytes: 1024 * 1024,
    };

    let prober = MediaProber::with_runner(config, Arc::new(mock_runner));
    let err = prober.probe_file(&poison_path).await.unwrap_err();

    match err {
        MediaError::ProbeTimeout { path, timeout_secs } => {
            assert!(path.contains("hung_file.mkv"));
            assert_eq!(timeout_secs, 10);
        }
        other => panic!("Expected ProbeTimeout, got {:?}", other),
    }
}

#[tokio::test]
async fn test_media_prober_unregistered_file_error() {
    let mock_runner = MockProbeRunner::new();
    let config = MediaProbeConfig::default();
    let prober = MediaProber::with_runner(config, Arc::new(mock_runner));

    let err = prober
        .probe_file(Path::new("/non/existent.mkv"))
        .await
        .unwrap_err();
    assert!(matches!(err, MediaError::CorruptedMedia(_)));
}

#[tokio::test]
async fn test_media_prober_oversized_output_protection() {
    let mut mock_runner = MockProbeRunner::new();
    let big_path = PathBuf::from("/media/overflow.mkv");
    let huge_output = vec![b' '; 1024 * 1024 + 1]; // 1 MB + 1 byte
    mock_runner.register_response(&big_path, huge_output);

    let config = MediaProbeConfig {
        ffprobe_path: PathBuf::from("mock_ffprobe"),
        timeout: Duration::from_secs(5),
        max_output_bytes: 1024 * 1024, // 1 MB ceiling
    };

    let prober = MediaProber::with_runner(config, Arc::new(mock_runner));
    let err = prober.probe_file(&big_path).await.unwrap_err();
    assert!(matches!(err, MediaError::MalformedProbeOutput(_)));
}
