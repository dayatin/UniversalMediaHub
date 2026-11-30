//! Integration tests for container remuxer, audio transcoding pipeline, and process guards (`FR-STM-001`, `FR-STM-005`, `ADR-006`).

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::Arc;
use umh_media::taxonomy::{AudioChannels, AudioCodec};
use umh_streaming::{
    build_audio_transcode_args, build_remux_args, sanitize_arg, AudioTranscodeOptions,
    AudioTranscodePipeline, MockAudioTranscodeRunner, MockRemuxRunner, OutputDestination,
    RemuxOptions, RemuxPipeline, TargetContainer, TranscodeProcessGuard,
};

#[test]
fn test_build_remux_args_pipe_fmp4_defaults() {
    let options = RemuxOptions::pipe_fmp4(PathBuf::from("/media/movies/movie.mkv"));
    let args = build_remux_args(&options).expect("Remux args build should succeed");

    let args_str: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();

    // Verify critical standard daemon flags
    assert_eq!(args_str[0], "-nostdin");
    assert_eq!(args_str[1], "-hide_banner");
    assert_eq!(args_str[2], "-loglevel");
    assert_eq!(args_str[3], "warning");

    // Verify input file flag
    assert_eq!(args_str[4], "-i");
    assert!(args_str[5].contains("movie.mkv"));

    // Verify default stream mapping
    assert_eq!(args_str[6], "-map");
    assert_eq!(args_str[7], "0:v:0");
    assert_eq!(args_str[8], "-map");
    assert_eq!(args_str[9], "0:a:0");

    // Verify Stage 2 Remux Invariant: Zero re-encoding (copy both video and audio)
    assert_eq!(args_str[10], "-c:v");
    assert_eq!(args_str[11], "copy");
    assert_eq!(args_str[12], "-c:a");
    assert_eq!(args_str[13], "copy");

    // Verify fragmented MP4 container flags for streaming
    assert_eq!(args_str[14], "-f");
    assert_eq!(args_str[15], "mp4");
    assert_eq!(args_str[16], "-movflags");
    assert_eq!(args_str[17], "frag_keyframe+empty_moov+default_base_moof");

    // Verify stdout pipe output destination
    assert_eq!(args_str[18], "pipe:1");
}

#[test]
fn test_build_remux_args_fast_seek_and_stream_selection() {
    let options = RemuxOptions::pipe_fmp4(PathBuf::from("C:\\media\\film.mkv"))
        .with_start_offset(142.500)
        .with_duration(60.0)
        .with_audio_stream(2);

    let args = build_remux_args(&options).expect("Args build should succeed");
    let args_str: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();

    // Fast seek MUST appear before -i for input seeking
    let ss_idx = args_str
        .iter()
        .position(|r| r == "-ss")
        .expect("-ss flag present");
    let i_idx = args_str
        .iter()
        .position(|r| r == "-i")
        .expect("-i flag present");
    assert!(
        ss_idx < i_idx,
        "Fast seek (-ss) must precede input file (-i)"
    );
    assert_eq!(args_str[ss_idx + 1], "142.500");

    // Duration flag
    let t_idx = args_str
        .iter()
        .position(|r| r == "-t")
        .expect("-t flag present");
    assert_eq!(args_str[t_idx + 1], "60.000");

    // Audio stream 2 mapped
    assert!(args_str.contains(&"0:a:2".to_string()));
}

#[test]
fn test_build_remux_args_target_containers_and_file_destination() {
    let target_file = PathBuf::from("/var/transcode/output.mkv");
    let options = RemuxOptions {
        input_path: PathBuf::from("/media/video.mp4"),
        target_container: TargetContainer::Matroska,
        start_offset_secs: None,
        duration_secs: None,
        video_stream_index: Some(0),
        audio_stream_index: Some(1),
        output_destination: OutputDestination::File(target_file.clone()),
    };

    let args = build_remux_args(&options).expect("Remux to MKV should succeed");
    let args_str: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();

    // Matroska format
    let f_idx = args_str.iter().position(|r| r == "-f").unwrap();
    assert_eq!(args_str[f_idx + 1], "matroska");

    // Output destination target file
    assert_eq!(args_str.last().unwrap(), &target_file.display().to_string());
}

#[test]
fn test_build_audio_transcode_args_aac_stereo_defaults() {
    let options = AudioTranscodeOptions::pipe_aac_stereo(
        PathBuf::from("/media/concert.mkv"),
        AudioCodec::TrueHd,
    );
    let args =
        build_audio_transcode_args(&options).expect("Audio transcode args build should succeed");
    let args_str: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();

    // Video stream MUST be copied losslessly (Stage 3 invariant)
    let cv_idx = args_str
        .iter()
        .position(|r| r == "-c:v")
        .expect("-c:v present");
    assert_eq!(args_str[cv_idx + 1], "copy");

    // Audio encoder: aac
    let ca_idx = args_str
        .iter()
        .position(|r| r == "-c:a")
        .expect("-c:a present");
    assert_eq!(args_str[ca_idx + 1], "aac");

    // Audio bitrate: 192k default
    let ba_idx = args_str
        .iter()
        .position(|r| r == "-b:a")
        .expect("-b:a present");
    assert_eq!(args_str[ba_idx + 1], "192k");

    // Audio channels: 2 (stereo downmix)
    let ac_idx = args_str
        .iter()
        .position(|r| r == "-ac")
        .expect("-ac present");
    assert_eq!(args_str[ac_idx + 1], "2");

    // Container: fMP4 over stdout pipe
    assert_eq!(args_str.last().unwrap(), "pipe:1");
}

#[test]
fn test_build_audio_transcode_args_opus_and_custom_settings() {
    let options =
        AudioTranscodeOptions::pipe_aac_stereo(PathBuf::from("/media/show.mkv"), AudioCodec::DtsHd)
            .with_target_codec(AudioCodec::Opus)
            .with_bitrate(128)
            .with_channels(AudioChannels::Stereo)
            .with_start_offset(30.0);

    let args = build_audio_transcode_args(&options).expect("Opus transcode args should succeed");
    let args_str: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();

    // Fast seek before input
    let ss_idx = args_str.iter().position(|r| r == "-ss").unwrap();
    let i_idx = args_str.iter().position(|r| r == "-i").unwrap();
    assert!(ss_idx < i_idx);
    assert_eq!(args_str[ss_idx + 1], "30.000");

    // Audio codec libopus
    let ca_idx = args_str.iter().position(|r| r == "-c:a").unwrap();
    assert_eq!(args_str[ca_idx + 1], "libopus");

    // Audio bitrate 128k
    let ba_idx = args_str.iter().position(|r| r == "-b:a").unwrap();
    assert_eq!(args_str[ba_idx + 1], "128k");
}

#[test]
fn test_build_audio_transcode_args_ac3_surround51() {
    let options = AudioTranscodeOptions::pipe_aac_stereo(
        PathBuf::from("/media/surround.mkv"),
        AudioCodec::TrueHd,
    )
    .with_target_codec(AudioCodec::Ac3)
    .with_bitrate(384)
    .with_channels(AudioChannels::Surround51);

    let args = build_audio_transcode_args(&options).expect("AC3 args should succeed");
    let args_str: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();

    let ca_idx = args_str.iter().position(|r| r == "-c:a").unwrap();
    assert_eq!(args_str[ca_idx + 1], "ac3");

    let ac_idx = args_str.iter().position(|r| r == "-ac").unwrap();
    assert_eq!(args_str[ac_idx + 1], "6");
}

#[tokio::test]
async fn test_mock_remux_pipeline_runner_dispatch() {
    let mock_runner = Arc::new(MockRemuxRunner::default());
    let pipeline = RemuxPipeline::with_runner(mock_runner.clone());

    let options = RemuxOptions::pipe_fmp4(PathBuf::from("/media/movie.mkv"));
    let session_id = "sess_test_remux_01";

    let mut guard = pipeline
        .start_remux(&options, session_id)
        .await
        .expect("Remux spawn should succeed");

    assert_eq!(mock_runner.call_count(), 1);
    assert_eq!(mock_runner.last_session_id().unwrap(), session_id);
    assert_eq!(guard.session_id(), session_id);

    // Guard kill check
    guard.kill().expect("Kill should succeed without errors");
}

#[tokio::test]
async fn test_mock_audio_transcode_pipeline_runner_dispatch() {
    let mock_runner = Arc::new(MockAudioTranscodeRunner::default());
    let pipeline = AudioTranscodePipeline::with_runner(mock_runner.clone());

    let options = AudioTranscodeOptions::pipe_aac_stereo(
        PathBuf::from("/media/audio_test.mkv"),
        AudioCodec::TrueHd,
    );
    let session_id = "sess_test_audio_01";

    let mut guard = pipeline
        .start_audio_transcode(&options, session_id)
        .await
        .expect("Audio transcode spawn should succeed");

    assert_eq!(mock_runner.call_count(), 1);
    assert_eq!(mock_runner.last_session_id().unwrap(), session_id);
    assert_eq!(guard.session_id(), session_id);

    guard.kill().expect("Kill should succeed");
}

#[test]
fn test_transcode_process_guard_scratch_cleanup_on_drop() {
    let temp_scratch =
        std::env::temp_dir().join(format!("umh_scratch_test_{}", rand::random::<u64>()));
    std::fs::create_dir_all(&temp_scratch).expect("Failed to create test scratch dir");
    assert!(temp_scratch.exists());

    {
        let _guard = TranscodeProcessGuard::mock("sess_drop_test", Some(temp_scratch.clone()));
        assert_eq!(_guard.scratch_dir(), Some(temp_scratch.as_path()));
        // _guard goes out of scope here; RAII drop must purge temp_scratch!
    }

    assert!(
        !temp_scratch.exists(),
        "Ephemeral scratch directory must be purged on drop"
    );
}

#[test]
fn test_argument_sanitization_null_byte_rejection() {
    assert!(sanitize_arg("valid_argument.mp4").is_ok());
    assert!(sanitize_arg("malicious\0arg").is_err());
}
