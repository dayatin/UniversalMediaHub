//! Integration and unit tests for hardware acceleration detection, full video transcoding,
//! zero-downtime CPU fallback, and 4K CPU prohibition (`FR-STM-004`, `FR-STM-005`, `NFR-RES-003`, `ADR-006`).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use umh_media::taxonomy::{HdrFormat, ResolutionLabel};
use umh_streaming::hwaccel::{
    HwAccelCapabilities, HwAccelDetector, HwAccelType, MockHwAccelProbeRunner, ToneMappingAlgorithm,
};
use umh_streaming::transcode::{
    build_full_transcode_args, FullTranscodeOptions, MockTranscodeRunner, TranscodePipeline,
};
use umh_streaming::StreamingError;

#[test]
fn test_hwaccel_properties() {
    let qsv = HwAccelType::IntelQsv;
    assert_eq!(qsv.as_str(), "Intel QSV");
    assert!(qsv.is_hardware());
    assert_eq!(qsv.h264_encoder(), "h264_qsv");
    assert_eq!(qsv.hevc_encoder(), "hevc_qsv");
    assert_eq!(qsv.recommended_concurrency_ceiling(), 6);
    assert!(!qsv.hwaccel_input_args().is_empty());

    let nvenc = HwAccelType::NvidiaNvenc;
    assert_eq!(nvenc.as_str(), "NVIDIA NVENC");
    assert!(nvenc.is_hardware());
    assert_eq!(nvenc.h264_encoder(), "h264_nvenc");
    assert_eq!(nvenc.hevc_encoder(), "hevc_nvenc");
    assert_eq!(nvenc.recommended_concurrency_ceiling(), 6);

    let cpu = HwAccelType::CpuFallback;
    assert_eq!(cpu.as_str(), "CPU Software Fallback");
    assert!(!cpu.is_hardware());
    assert_eq!(cpu.h264_encoder(), "libx264");
    assert_eq!(cpu.hevc_encoder(), "libx265");
    assert_eq!(cpu.recommended_concurrency_ceiling(), 2);
    assert!(cpu.hwaccel_input_args().is_empty());

    let cpu_caps = HwAccelCapabilities::cpu_only();
    assert_eq!(cpu_caps.preferred, HwAccelType::CpuFallback);
    assert!(!cpu_caps.has_gpu_acceleration);
    assert_eq!(cpu_caps.max_concurrency, 2);
}

#[tokio::test]
async fn test_hwaccel_detector_preferences() {
    let dummy_path = Path::new("ffmpeg");

    // Scenario 1: QSV available
    let detector_qsv = HwAccelDetector::with_runner(Arc::new(MockHwAccelProbeRunner::with_qsv()));
    let caps_qsv = detector_qsv.detect(dummy_path).await;
    assert_eq!(caps_qsv.preferred, HwAccelType::IntelQsv);
    assert!(caps_qsv.has_gpu_acceleration);
    assert_eq!(caps_qsv.max_concurrency, 6);
    assert!(caps_qsv.available_engines.contains(&HwAccelType::IntelQsv));
    assert!(caps_qsv
        .available_engines
        .contains(&HwAccelType::CpuFallback));

    // Scenario 2: NVENC available (no QSV)
    let detector_nvenc =
        HwAccelDetector::with_runner(Arc::new(MockHwAccelProbeRunner::with_nvenc()));
    let caps_nvenc = detector_nvenc.detect(dummy_path).await;
    assert_eq!(caps_nvenc.preferred, HwAccelType::NvidiaNvenc);
    assert!(caps_nvenc.has_gpu_acceleration);
    assert_eq!(caps_nvenc.max_concurrency, 6);

    // Scenario 3: CPU only
    let detector_cpu = HwAccelDetector::with_runner(Arc::new(MockHwAccelProbeRunner::cpu_only()));
    let caps_cpu = detector_cpu.detect(dummy_path).await;
    assert_eq!(caps_cpu.preferred, HwAccelType::CpuFallback);
    assert!(!caps_cpu.has_gpu_acceleration);
    assert_eq!(caps_cpu.max_concurrency, 2);
    assert_eq!(caps_cpu.available_engines, vec![HwAccelType::CpuFallback]);

    // Scenario 4: Multiple GPU engines available -> verifies priority order
    // Priority: Intel QSV > NVIDIA NVENC > AMD AMF > Apple VideoToolbox > Linux VA-API
    let mock_multi = MockHwAccelProbeRunner::new(&["h264_amf", "h264_nvenc", "libx264"]);
    let detector_multi = HwAccelDetector::with_runner(Arc::new(mock_multi));
    let caps_multi = detector_multi.detect(dummy_path).await;
    assert_eq!(caps_multi.preferred, HwAccelType::NvidiaNvenc);
    assert_eq!(
        caps_multi.available_engines,
        vec![
            HwAccelType::NvidiaNvenc,
            HwAccelType::AmdAmf,
            HwAccelType::CpuFallback,
        ]
    );
}

#[test]
fn test_build_full_transcode_args_hardware_nvenc() {
    let opts = FullTranscodeOptions::pipe_fmp4_1080p(
        PathBuf::from("/media/movies/movie.mkv"),
        "session-hw-1",
    )
    .with_hw_accel(HwAccelType::NvidiaNvenc)
    .with_resolution_and_bitrate(ResolutionLabel::Res1080p, 6000);

    let args = build_full_transcode_args(&opts).expect("Args building should succeed");
    let args_str: Vec<String> = args
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    // Verify hardware acceleration input flags
    assert!(args_str.contains(&"-hwaccel".to_string()));
    assert!(args_str.contains(&"cuda".to_string()));

    // Verify video encoder
    assert!(args_str.contains(&"-c:v".to_string()));
    assert!(args_str.contains(&"h264_nvenc".to_string()));

    // Verify bitrate and scale
    assert!(args_str.contains(&"-b:v".to_string()));
    assert!(args_str.contains(&"6000k".to_string()));
    assert!(
        args_str.contains(&"scale=w=1920:h=1080:force_original_aspect_ratio=decrease".to_string())
    );

    // Verify container and pipe stdout
    assert!(args_str.contains(&"-f".to_string()));
    assert!(args_str.contains(&"mp4".to_string()));
    assert!(args_str.contains(&"pipe:1".to_string()));
}

#[test]
fn test_build_full_transcode_args_cpu_fallback_guardrails() {
    let opts = FullTranscodeOptions::pipe_fmp4_1080p(
        PathBuf::from("/media/movies/movie.mkv"),
        "session-cpu-1",
    )
    .with_hw_accel(HwAccelType::CpuFallback)
    .with_resolution_and_bitrate(ResolutionLabel::Res720p, 3000);

    let args = build_full_transcode_args(&opts).expect("Args building should succeed");
    let args_str: Vec<String> = args
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    // Verify CPU software encoder and NFR-RES-003 constraints (2 threads max, veryfast, crf 22)
    assert!(args_str.contains(&"-c:v".to_string()));
    assert!(args_str.contains(&"libx264".to_string()));
    assert!(args_str.contains(&"-preset".to_string()));
    assert!(args_str.contains(&"veryfast".to_string()));
    assert!(args_str.contains(&"-crf".to_string()));
    assert!(args_str.contains(&"22".to_string()));
    assert!(args_str.contains(&"-threads".to_string()));
    assert!(args_str.contains(&"2".to_string()));

    // Verify scaling for 720p
    assert!(
        args_str.contains(&"scale=w=1280:h=720:force_original_aspect_ratio=decrease".to_string())
    );
}

#[test]
fn test_build_full_transcode_args_fast_seek_and_subtitles() {
    let sub_path = PathBuf::from("C:\\media\\subtitles\\movie.srt");
    let opts = FullTranscodeOptions::pipe_fmp4_1080p(
        PathBuf::from("C:\\media\\movie.mkv"),
        "session-sub-1",
    )
    .with_start_offset(45.5)
    .with_subtitle_burn_in(Some(sub_path));

    let args = build_full_transcode_args(&opts).expect("Args building should succeed");
    let args_str: Vec<String> = args
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    // Verify fast keyframe seeking: -ss MUST occur before -i
    let ss_idx = args_str
        .iter()
        .position(|a| a == "-ss")
        .expect("-ss must be present");
    let i_idx = args_str
        .iter()
        .position(|a| a == "-i")
        .expect("-i must be present");
    assert!(
        ss_idx < i_idx,
        "Fast seeking (-ss) must precede input file (-i)"
    );
    assert_eq!(args_str[ss_idx + 1], "45.500");

    // Verify subtitle burn-in filter insertion
    let vf_idx = args_str
        .iter()
        .position(|a| a == "-vf")
        .expect("-vf must be present");
    let vf_val = &args_str[vf_idx + 1];
    assert!(vf_val.contains("subtitles='C\\:/media/subtitles/movie.srt'"));
    assert!(vf_val.contains("scale=w=1920:h=1080:force_original_aspect_ratio=decrease"));
}

#[tokio::test]
async fn test_transcode_pipeline_happy_path_hardware() {
    let mock_runner = Arc::new(MockTranscodeRunner::default());
    let pipeline = TranscodePipeline::with_runner(mock_runner.clone());

    let opts =
        FullTranscodeOptions::pipe_fmp4_1080p(PathBuf::from("/media/video.mp4"), "session-happy-1")
            .with_hw_accel(HwAccelType::IntelQsv);

    let guard = pipeline
        .start_transcode_with_fallback(&opts, "session-happy-1")
        .await
        .expect("Transcode should spawn");

    assert_eq!(guard.session_id(), "session-happy-1");
    assert_eq!(mock_runner.call_count(), 1);
    assert_eq!(
        mock_runner.last_session_id().as_deref(),
        Some("session-happy-1")
    );
}

#[tokio::test]
async fn test_transcode_pipeline_zero_downtime_cpu_fallback() {
    // Inject 1 failure on the first call (simulating GPU hardware crash/driver error)
    let mock_runner = Arc::new(MockTranscodeRunner::with_failures(1));
    let pipeline = TranscodePipeline::with_runner(mock_runner.clone());

    let opts = FullTranscodeOptions::pipe_fmp4_1080p(
        PathBuf::from("/media/video.mp4"),
        "session-fallback-1",
    )
    .with_hw_accel(HwAccelType::NvidiaNvenc)
    .with_resolution_and_bitrate(ResolutionLabel::Res1080p, 6000);

    let guard = pipeline
        .start_transcode_with_fallback(&opts, "session-fallback-1")
        .await
        .expect("Fallback to CPU should succeed seamlessly");

    assert_eq!(guard.session_id(), "session-fallback-1");
    // Should have invoked spawn twice: first for NVENC (failed), second for CPU fallback (succeeded)
    assert_eq!(mock_runner.call_count(), 2);

    // Verify second call used CPU software fallback flags
    let last_args = mock_runner
        .last_args()
        .expect("Second spawn must record args");
    let args_str: Vec<String> = last_args
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    assert!(args_str.contains(&"-c:v".to_string()));
    assert!(args_str.contains(&"libx264".to_string()));
    assert!(args_str.contains(&"-preset".to_string()));
    assert!(args_str.contains(&"veryfast".to_string()));
    assert!(args_str.contains(&"-threads".to_string()));
    assert!(args_str.contains(&"2".to_string()));
}

#[tokio::test]
async fn test_transcode_pipeline_4k_cpu_transcode_prohibition_on_fallback() {
    // Inject 1 failure simulating GPU failure on a 4K transcode request
    let mock_runner = Arc::new(MockTranscodeRunner::with_failures(1));
    let pipeline = TranscodePipeline::with_runner(mock_runner.clone());

    let opts =
        FullTranscodeOptions::pipe_fmp4_1080p(PathBuf::from("/media/4k_video.mkv"), "session-4k-1")
            .with_hw_accel(HwAccelType::IntelQsv)
            .with_resolution_and_bitrate(ResolutionLabel::Res2160p_4K, 25000);

    let result = pipeline
        .start_transcode_with_fallback(&opts, "session-4k-1")
        .await;

    // Must be rejected under NFR-RES-003: CPU 4K transcoding is strictly prohibited
    match result {
        Err(StreamingError::Cpu4kTranscodeProhibited { version_id, reason }) => {
            assert_eq!(version_id, "session-4k-1");
            assert!(reason.contains("4K CPU software transcoding is strictly prohibited"));
        }
        other => panic!("Expected Cpu4kTranscodeProhibited, got {:?}", other),
    }

    // Only 1 spawn call attempted (GPU); CPU fallback was never attempted due to prohibition
    assert_eq!(mock_runner.call_count(), 1);
}

#[tokio::test]
async fn test_transcode_pipeline_cpu_initial_failure_returns_immediately() {
    // If initial engine was already CPU and fails, do not attempt infinite fallback
    let mock_runner = Arc::new(MockTranscodeRunner::with_failures(1));
    let pipeline = TranscodePipeline::with_runner(mock_runner.clone());

    let opts = FullTranscodeOptions::pipe_fmp4_1080p(
        PathBuf::from("/media/video.mp4"),
        "session-cpu-fail",
    )
    .with_hw_accel(HwAccelType::CpuFallback);

    let result = pipeline
        .start_transcode_with_fallback(&opts, "session-cpu-fail")
        .await;

    assert!(result.is_err());
    assert_eq!(mock_runner.call_count(), 1);
}

#[tokio::test]
async fn test_startup_gpu_probe_report_and_vaapi_videotoolbox_order() {
    let vt_only = MockHwAccelProbeRunner::new(&["h264_videotoolbox", "h264_vaapi", "libx264"]);
    let report = HwAccelDetector::with_runner(Arc::new(vt_only))
        .probe_startup(Path::new("ffmpeg"))
        .await;

    assert_eq!(
        report.capabilities.preferred,
        HwAccelType::AppleVideoToolbox
    );
    assert_eq!(
        report.capabilities.available_engines,
        vec![
            HwAccelType::AppleVideoToolbox,
            HwAccelType::LinuxVaapi,
            HwAccelType::CpuFallback,
        ]
    );
    assert!(report.capabilities.has_gpu_acceleration);
    assert!(report.tonemap_supported);
    let summary = report.boot_summary();
    assert!(summary.contains("h264=h264_videotoolbox"));
    assert!(summary.contains("hdr_tonemap=true"));
}

#[tokio::test]
async fn test_hdr_to_sdr_tonemapping_and_vaapi_flags_preserved_on_fallback() {
    let opts = FullTranscodeOptions::pipe_fmp4_1080p(
        PathBuf::from("/media/hdr_movie.mkv"),
        "session-hdr-vaapi",
    )
    .with_hw_accel(HwAccelType::LinuxVaapi)
    .with_hdr_to_sdr(HdrFormat::Hdr10, ToneMappingAlgorithm::Bt2390);

    let args: Vec<String> = build_full_transcode_args(&opts)
        .expect("vaapi hdr args build should succeed")
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();

    assert!(args.contains(&"-vaapi_device".to_string()));
    assert!(args.windows(2).any(|w| w == ["-c:v", "h264_vaapi"]));
    assert!(args.windows(2).any(|w| w == ["-colorspace", "bt709"]));
    assert!(args.windows(2).any(|w| w == ["-color_primaries", "bt709"]));
    assert!(args.windows(2).any(|w| w == ["-color_trc", "bt709"]));
    assert!(args.windows(2).any(|w| w == ["-color_range", "tv"]));

    let vf_idx = args.iter().position(|a| a == "-vf").expect("-vf missing");
    assert!(args[vf_idx + 1].contains("zscale=t=linear:npl=100"));
    assert!(args[vf_idx + 1].contains("tonemap=bt2390:desat=0"));
    assert!(args[vf_idx + 1].contains("format=nv12,hwupload"));

    // Verify zero-downtime fallback to libx264 preserves HDR->SDR tone-mapping filters
    let mock_runner = Arc::new(MockTranscodeRunner::with_failures(1));
    let pipeline = TranscodePipeline::with_runner(mock_runner.clone());
    pipeline
        .start_transcode_with_fallback(&opts, "session-hdr-fallback")
        .await
        .expect("CPU fallback should preserve HDR tone-mapping");

    let fallback_args: Vec<String> = mock_runner
        .last_args()
        .expect("fallback args captured")
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(fallback_args.windows(2).any(|w| w == ["-c:v", "libx264"]));
    assert!(fallback_args
        .windows(2)
        .any(|w| w == ["-color_trc", "bt709"]));
    let fb_vf_idx = fallback_args
        .iter()
        .position(|a| a == "-vf")
        .expect("fallback -vf");
    assert!(fallback_args[fb_vf_idx + 1].contains("tonemap=bt2390:desat=0"));
    assert!(!fallback_args[fb_vf_idx + 1].contains("hwupload"));
}
