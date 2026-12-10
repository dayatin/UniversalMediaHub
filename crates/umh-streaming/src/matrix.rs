//! Direct Play capability matrix and deterministic 4-stage playback decision cascade (`FR-STM-001`, `ADR-006`, `NFR-RES-003`).
//!
//! Evaluates client capabilities against media container and streams to select the lowest-overhead
//! playback mechanism:
//! 1. **Direct Play:** Client natively parses container, video, audio, and subtitles. HTTP 206 byte streaming (0% CPU).
//! 2. **Direct Stream (Remux):** Video and audio codecs supported; container format repackaged (e.g. MKV -> fMP4) in RAM (< 2% CPU).
//! 3. **Audio Transcode:** Video codec supported; audio stream re-encoded (e.g. TrueHD -> AAC) or downmixed (< 5% CPU).
//! 4. **Full Transcode:** Video codec/resolution incompatible or bandwidth restricted. GPU hardware acceleration or bounded CPU fallback.
//!
//! **CPU 4K Prohibition Guardrail (`NFR-RES-003`):** 4K transcoding is strictly prohibited on CPU-only hosts to prevent
//! thread and CPU starvation on standard 16 GB baseline systems.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use umh_media::models::MediaVersion;
use umh_media::taxonomy::{AudioChannels, AudioCodec, HdrFormat, ResolutionLabel, SubtitleCodec};

/// Supported client platform ecosystems.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClientPlatform {
    /// Modern Chromium-based desktop or mobile browser.
    WebChrome,
    /// Apple Safari browser (iOS/macOS).
    WebSafari,
    /// Mozilla Firefox desktop or mobile browser.
    WebFirefox,
    /// Microsoft Edge browser.
    WebEdge,
    /// Android TV client running native Media3 texture engine.
    AndroidTvMedia3,
    /// Android mobile phone or tablet.
    AndroidMobile,
    /// Apple TV native client.
    AppleTvNative,
    /// iOS native mobile client.
    IosNative,
    /// macOS native desktop client.
    MacNative,
    /// Desktop client backed by libmpv (supports virtually all formats).
    DesktopMpv,
    /// Generic or custom client profile.
    Generic(String),
}

/// Comprehensive client device playback capability profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientDeviceProfile {
    /// Profile identifier or device model descriptor.
    pub client_id: String,
    /// Target client platform family.
    pub platform: ClientPlatform,
    /// Supported media container extensions (e.g. "mp4", "mkv", "webm", "ts", "hls").
    pub supported_containers: HashSet<String>,
    /// Supported video codec identifiers (e.g. "h264", "hevc", "av1", "vp9").
    pub supported_video_codecs: HashSet<String>,
    /// Supported audio codecs.
    pub supported_audio_codecs: HashSet<AudioCodec>,
    /// Supported subtitle format codecs.
    pub supported_subtitle_codecs: HashSet<SubtitleCodec>,
    /// Supported High Dynamic Range color formats.
    pub supported_hdr_formats: HashSet<HdrFormat>,
    /// Maximum supported video resolution ceiling.
    pub max_resolution: ResolutionLabel,
    /// Optional client-side bandwidth bitrate ceiling in kbps.
    pub max_bitrate_kbps: Option<u32>,
    /// Maximum physical audio channel output layout.
    pub max_audio_channels: AudioChannels,
}

impl ClientDeviceProfile {
    /// Constructs capability profile for modern Google Chrome / Chromium desktop browsers.
    pub fn web_chrome() -> Self {
        let mut supported_containers = HashSet::new();
        supported_containers.insert("mp4".into());
        supported_containers.insert("webm".into());

        let mut supported_video_codecs = HashSet::new();
        supported_video_codecs.insert("h264".into());
        supported_video_codecs.insert("vp9".into());
        supported_video_codecs.insert("av1".into());

        let mut supported_audio_codecs = HashSet::new();
        supported_audio_codecs.insert(AudioCodec::Aac);
        supported_audio_codecs.insert(AudioCodec::Opus);
        supported_audio_codecs.insert(AudioCodec::Mp3);
        supported_audio_codecs.insert(AudioCodec::Flac);
        supported_audio_codecs.insert(AudioCodec::Vorbis);

        let mut supported_subtitle_codecs = HashSet::new();
        supported_subtitle_codecs.insert(SubtitleCodec::WebVtt);

        let mut supported_hdr_formats = HashSet::new();
        supported_hdr_formats.insert(HdrFormat::Sdr);

        Self {
            client_id: "web-chrome-desktop".into(),
            platform: ClientPlatform::WebChrome,
            supported_containers,
            supported_video_codecs,
            supported_audio_codecs,
            supported_subtitle_codecs,
            supported_hdr_formats,
            max_resolution: ResolutionLabel::Res2160p_4K,
            max_bitrate_kbps: None,
            max_audio_channels: AudioChannels::Stereo,
        }
    }

    /// Constructs capability profile for Apple Safari (macOS / iPadOS / iOS).
    pub fn web_safari() -> Self {
        let mut supported_containers = HashSet::new();
        supported_containers.insert("mp4".into());
        supported_containers.insert("mov".into());
        supported_containers.insert("hls".into());

        let mut supported_video_codecs = HashSet::new();
        supported_video_codecs.insert("h264".into());
        supported_video_codecs.insert("hevc".into());

        let mut supported_audio_codecs = HashSet::new();
        supported_audio_codecs.insert(AudioCodec::Aac);
        supported_audio_codecs.insert(AudioCodec::Ac3);
        supported_audio_codecs.insert(AudioCodec::Eac3);
        supported_audio_codecs.insert(AudioCodec::Mp3);
        supported_audio_codecs.insert(AudioCodec::Flac);

        let mut supported_subtitle_codecs = HashSet::new();
        supported_subtitle_codecs.insert(SubtitleCodec::WebVtt);

        let mut supported_hdr_formats = HashSet::new();
        supported_hdr_formats.insert(HdrFormat::Sdr);
        supported_hdr_formats.insert(HdrFormat::Hdr10);
        supported_hdr_formats.insert(HdrFormat::DolbyVision);

        Self {
            client_id: "web-safari".into(),
            platform: ClientPlatform::WebSafari,
            supported_containers,
            supported_video_codecs,
            supported_audio_codecs,
            supported_subtitle_codecs,
            supported_hdr_formats,
            max_resolution: ResolutionLabel::Res2160p_4K,
            max_bitrate_kbps: None,
            max_audio_channels: AudioChannels::Surround51,
        }
    }

    /// Constructs capability profile for Android TV running AndroidX Media3 player (`AMB-02`).
    pub fn android_tv() -> Self {
        let mut supported_containers = HashSet::new();
        supported_containers.insert("mkv".into());
        supported_containers.insert("mp4".into());
        supported_containers.insert("webm".into());
        supported_containers.insert("ts".into());
        supported_containers.insert("hls".into());

        let mut supported_video_codecs = HashSet::new();
        supported_video_codecs.insert("h264".into());
        supported_video_codecs.insert("hevc".into());
        supported_video_codecs.insert("vp9".into());
        supported_video_codecs.insert("av1".into());

        let mut supported_audio_codecs = HashSet::new();
        supported_audio_codecs.insert(AudioCodec::Aac);
        supported_audio_codecs.insert(AudioCodec::Ac3);
        supported_audio_codecs.insert(AudioCodec::Eac3);
        supported_audio_codecs.insert(AudioCodec::Dts);
        supported_audio_codecs.insert(AudioCodec::DtsHd);
        supported_audio_codecs.insert(AudioCodec::TrueHd);
        supported_audio_codecs.insert(AudioCodec::Flac);
        supported_audio_codecs.insert(AudioCodec::Opus);
        supported_audio_codecs.insert(AudioCodec::Mp3);

        let mut supported_subtitle_codecs = HashSet::new();
        supported_subtitle_codecs.insert(SubtitleCodec::SubRip);
        supported_subtitle_codecs.insert(SubtitleCodec::WebVtt);
        supported_subtitle_codecs.insert(SubtitleCodec::Ass);
        supported_subtitle_codecs.insert(SubtitleCodec::Pgs);

        let mut supported_hdr_formats = HashSet::new();
        supported_hdr_formats.insert(HdrFormat::Sdr);
        supported_hdr_formats.insert(HdrFormat::Hdr10);
        supported_hdr_formats.insert(HdrFormat::Hdr10Plus);
        supported_hdr_formats.insert(HdrFormat::DolbyVision);
        supported_hdr_formats.insert(HdrFormat::Hlg);

        Self {
            client_id: "android-tv-media3".into(),
            platform: ClientPlatform::AndroidTvMedia3,
            supported_containers,
            supported_video_codecs,
            supported_audio_codecs,
            supported_subtitle_codecs,
            supported_hdr_formats,
            max_resolution: ResolutionLabel::Res2160p_4K,
            max_bitrate_kbps: None,
            max_audio_channels: AudioChannels::Surround71,
        }
    }

    /// Constructs capability profile for native iOS AVPlayer / Media client.
    pub fn ios_native() -> Self {
        let mut supported_containers = HashSet::new();
        supported_containers.insert("mp4".into());
        supported_containers.insert("mov".into());
        supported_containers.insert("hls".into());

        let mut supported_video_codecs = HashSet::new();
        supported_video_codecs.insert("h264".into());
        supported_video_codecs.insert("hevc".into());

        let mut supported_audio_codecs = HashSet::new();
        supported_audio_codecs.insert(AudioCodec::Aac);
        supported_audio_codecs.insert(AudioCodec::Ac3);
        supported_audio_codecs.insert(AudioCodec::Eac3);
        supported_audio_codecs.insert(AudioCodec::Flac);
        supported_audio_codecs.insert(AudioCodec::Mp3);

        let mut supported_subtitle_codecs = HashSet::new();
        supported_subtitle_codecs.insert(SubtitleCodec::WebVtt);
        supported_subtitle_codecs.insert(SubtitleCodec::SubRip);

        let mut supported_hdr_formats = HashSet::new();
        supported_hdr_formats.insert(HdrFormat::Sdr);
        supported_hdr_formats.insert(HdrFormat::Hdr10);
        supported_hdr_formats.insert(HdrFormat::DolbyVision);

        Self {
            client_id: "ios-native".into(),
            platform: ClientPlatform::IosNative,
            supported_containers,
            supported_video_codecs,
            supported_audio_codecs,
            supported_subtitle_codecs,
            supported_hdr_formats,
            max_resolution: ResolutionLabel::Res2160p_4K,
            max_bitrate_kbps: None,
            max_audio_channels: AudioChannels::Surround51,
        }
    }

    /// Constructs capability profile for Desktop client running native libmpv backend.
    pub fn desktop_mpv() -> Self {
        let mut supported_containers = HashSet::new();
        for c in ["mkv", "mp4", "webm", "avi", "mov", "ts", "hls", "flv"] {
            supported_containers.insert(c.into());
        }

        let mut supported_video_codecs = HashSet::new();
        for v in [
            "h264",
            "hevc",
            "av1",
            "vp9",
            "mpeg4",
            "mpeg2video",
            "vc1",
            "wmv3",
        ] {
            supported_video_codecs.insert(v.into());
        }

        let mut supported_audio_codecs = HashSet::new();
        supported_audio_codecs.insert(AudioCodec::Aac);
        supported_audio_codecs.insert(AudioCodec::Ac3);
        supported_audio_codecs.insert(AudioCodec::Eac3);
        supported_audio_codecs.insert(AudioCodec::Dts);
        supported_audio_codecs.insert(AudioCodec::DtsHd);
        supported_audio_codecs.insert(AudioCodec::TrueHd);
        supported_audio_codecs.insert(AudioCodec::Flac);
        supported_audio_codecs.insert(AudioCodec::Opus);
        supported_audio_codecs.insert(AudioCodec::Mp3);
        supported_audio_codecs.insert(AudioCodec::Vorbis);
        supported_audio_codecs.insert(AudioCodec::Pcm);

        let mut supported_subtitle_codecs = HashSet::new();
        supported_subtitle_codecs.insert(SubtitleCodec::SubRip);
        supported_subtitle_codecs.insert(SubtitleCodec::Ass);
        supported_subtitle_codecs.insert(SubtitleCodec::WebVtt);
        supported_subtitle_codecs.insert(SubtitleCodec::Pgs);
        supported_subtitle_codecs.insert(SubtitleCodec::VobSub);
        supported_subtitle_codecs.insert(SubtitleCodec::DvbSub);

        let mut supported_hdr_formats = HashSet::new();
        supported_hdr_formats.insert(HdrFormat::Sdr);
        supported_hdr_formats.insert(HdrFormat::Hdr10);
        supported_hdr_formats.insert(HdrFormat::Hdr10Plus);
        supported_hdr_formats.insert(HdrFormat::DolbyVision);
        supported_hdr_formats.insert(HdrFormat::Hlg);

        Self {
            client_id: "desktop-mpv".into(),
            platform: ClientPlatform::DesktopMpv,
            supported_containers,
            supported_video_codecs,
            supported_audio_codecs,
            supported_subtitle_codecs,
            supported_hdr_formats,
            max_resolution: ResolutionLabel::Res4320p_8K,
            max_bitrate_kbps: None,
            max_audio_channels: AudioChannels::Surround71,
        }
    }

    /// Evaluates if the specified container extension is natively supported.
    pub fn supports_container(&self, container: &str) -> bool {
        let clean = container.trim().trim_start_matches('.').to_lowercase();
        self.supported_containers.contains(&clean)
    }

    /// Evaluates if the specified video codec identifier is natively supported.
    pub fn supports_video_codec(&self, codec: &str) -> bool {
        let normalized = normalize_video_codec(codec);
        self.supported_video_codecs.contains(normalized)
    }

    /// Evaluates if the specified audio codec is natively supported.
    pub fn supports_audio_codec(&self, codec: &AudioCodec) -> bool {
        self.supported_audio_codecs.contains(codec)
    }

    /// Evaluates if the specified subtitle codec format is natively supported.
    pub fn supports_subtitle_codec(&self, codec: &SubtitleCodec) -> bool {
        self.supported_subtitle_codecs.contains(codec)
    }

    /// Evaluates if the specified High Dynamic Range format profile is natively supported.
    pub fn supports_hdr(&self, hdr: &HdrFormat) -> bool {
        self.supported_hdr_formats.contains(hdr)
    }

    /// Returns the client's preferred default target container when remuxing is required.
    pub fn preferred_container(&self) -> String {
        if self.supported_containers.contains("mp4") {
            "mp4".into()
        } else if self.supported_containers.contains("mkv") {
            "mkv".into()
        } else if self.supported_containers.contains("webm") {
            "webm".into()
        } else {
            "hls".into()
        }
    }

    /// Returns the client's preferred default audio codec for audio transcoding.
    pub fn preferred_audio_codec(&self) -> AudioCodec {
        if self.supported_audio_codecs.contains(&AudioCodec::Aac) {
            AudioCodec::Aac
        } else if self.supported_audio_codecs.contains(&AudioCodec::Opus) {
            AudioCodec::Opus
        } else if self.supported_audio_codecs.contains(&AudioCodec::Mp3) {
            AudioCodec::Mp3
        } else {
            AudioCodec::Aac
        }
    }

    /// Returns the client's preferred default video codec for full transcoding.
    pub fn preferred_video_codec(&self) -> String {
        if self.supported_video_codecs.contains("h264") {
            "h264".into()
        } else if self.supported_video_codecs.contains("hevc") {
            "hevc".into()
        } else if self.supported_video_codecs.contains("vp9") {
            "vp9".into()
        } else {
            "h264".into()
        }
    }
}

/// Normalizes various vendor / container video codec naming conventions.
pub fn normalize_video_codec(codec: &str) -> &str {
    let clean = codec.trim().to_lowercase();
    match clean.as_str() {
        "h264" | "avc" | "avc1" | "x264" => "h264",
        "hevc" | "h265" | "hev1" | "hvc1" | "x265" => "hevc",
        "av1" | "av01" => "av1",
        "vp9" | "vp09" => "vp9",
        "vp8" => "vp8",
        "mpeg4" | "mp4v" => "mpeg4",
        "mpeg2video" | "mp2v" => "mpeg2video",
        "vc1" => "vc1",
        _ => "unknown",
    }
}

/// Extracts clean container extension from a file name or path.
pub fn extract_container(path_or_filename: &str) -> String {
    let clean = path_or_filename.trim();
    if let Some(idx) = clean.rfind('.') {
        clean[idx + 1..].to_lowercase()
    } else {
        clean.to_lowercase()
    }
}

/// Playback options supplied when evaluating a streaming decision.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaybackRequestOptions {
    /// Desired audio stream index in the media container.
    pub selected_audio_index: Option<u32>,
    /// Desired subtitle stream index in the media container.
    pub selected_subtitle_index: Option<u32>,
    /// Optional dynamic bandwidth or WAN bitrate limit in kbps.
    pub bandwidth_limit_kbps: Option<u32>,
    /// Whether host machine has detected hardware GPU acceleration (QSV, NVENC, AMF, VA-API).
    pub has_gpu_accel: bool,
    /// Explicit request to force video transcoding (e.g. debugging or testing).
    pub force_transcode: bool,
    /// Opt-in server-side FFmpeg Lanczos/libplacebo upscaling filter hook (off by default).
    #[serde(default)]
    pub server_upscale: bool,
}

/// Deterministic 4-stage playback decision cascade outputs (`ADR-006`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamingDecision {
    /// Stage 1: Zero transcode; direct line-rate HTTP 206 Partial Content byte-range delivery.
    DirectPlay {
        /// Container format.
        container: String,
    },
    /// Stage 2: Video and audio streams copied losslessly; container repackaged into fMP4 or HLS.
    DirectStream {
        /// Source container format.
        source_container: String,
        /// Target container format.
        target_container: String,
        /// Reason for remuxing.
        reason: String,
    },
    /// Stage 3: Video stream copied losslessly; audio stream re-encoded or downmixed.
    AudioTranscode {
        /// Source audio codec.
        source_audio_codec: AudioCodec,
        /// Target audio codec (typically AAC or Opus).
        target_audio_codec: AudioCodec,
        /// Target audio channel count.
        target_channels: AudioChannels,
        /// Target container format.
        container: String,
        /// Reason for audio transcode.
        reason: String,
    },
    /// Stage 4: Video and/or audio re-encoded (e.g. codec mismatch, HDR tonemapping, resolution scaling, bitrate capping).
    FullTranscode {
        /// Target video codec (e.g. "h264").
        target_video_codec: String,
        /// Target resolution tier.
        target_resolution: ResolutionLabel,
        /// Target video bitrate in kbps.
        target_bitrate_kbps: u32,
        /// Target audio codec.
        target_audio_codec: AudioCodec,
        /// Target audio channels.
        target_channels: AudioChannels,
        /// Hardware acceleration candidate if available.
        hw_accel_candidate: Option<String>,
        /// Whether subtitle burn-in is required into video frames.
        burn_in_subtitles: bool,
        /// Reason for video transcode.
        reason: String,
    },
    /// Playback is prohibited by host policy (e.g. 4K CPU-only transcoding without GPU acceleration).
    Prohibited {
        /// Rejection reason and mitigation advice.
        reason: String,
    },
}

impl StreamingDecision {
    /// Whether decision represents zero-overhead Direct Play.
    pub fn is_direct_play(&self) -> bool {
        matches!(self, Self::DirectPlay { .. })
    }

    /// Whether decision represents container remuxing without re-encoding.
    pub fn is_direct_stream(&self) -> bool {
        matches!(self, Self::DirectStream { .. })
    }

    /// Whether decision represents audio transcoding with video copy.
    pub fn is_audio_transcode(&self) -> bool {
        matches!(self, Self::AudioTranscode { .. })
    }

    /// Whether decision represents full video re-encoding.
    pub fn is_full_transcode(&self) -> bool {
        matches!(self, Self::FullTranscode { .. })
    }

    /// Whether decision represents a policy prohibition.
    pub fn is_prohibited(&self) -> bool {
        matches!(self, Self::Prohibited { .. })
    }

    /// Whether decision consumes heavy video transcode capacity.
    pub fn consumes_transcode_slot(&self) -> bool {
        matches!(self, Self::FullTranscode { .. })
    }

    /// Readable category name.
    pub fn category_name(&self) -> &'static str {
        match self {
            Self::DirectPlay { .. } => "DirectPlay",
            Self::DirectStream { .. } => "DirectStream",
            Self::AudioTranscode { .. } => "AudioTranscode",
            Self::FullTranscode { .. } => "FullTranscode",
            Self::Prohibited { .. } => "Prohibited",
        }
    }
}

/// Evaluates the 4-stage playback decision cascade for a media version against client capabilities.
pub fn evaluate_playback_decision(
    client: &ClientDeviceProfile,
    media_version: &MediaVersion,
    container_hint: Option<&str>,
    options: &PlaybackRequestOptions,
) -> StreamingDecision {
    let source_container = container_hint
        .map(ToString::to_string)
        .unwrap_or_else(|| extract_container(&media_version.file_id));

    let is_4k = media_version.resolution >= ResolutionLabel::Res2160p_4K;

    // Helper closure to enforce 4K CPU prohibition guardrail (NFR-RES-003)
    let prohibit_4k_cpu = |reason: &str| -> StreamingDecision {
        StreamingDecision::Prohibited {
            reason: format!(
                "4K video transcoding is strictly prohibited on CPU-only hosts: {reason}. \
                 Please choose a 1080p edition or use a Direct Play capable client."
            ),
        }
    };

    // 0. Forced transcode request
    if options.force_transcode {
        if is_4k && !options.has_gpu_accel {
            return prohibit_4k_cpu(
                "Forced transcode requested on 4K content without GPU acceleration",
            );
        }
        return StreamingDecision::FullTranscode {
            target_video_codec: client.preferred_video_codec(),
            target_resolution: media_version.resolution.min(client.max_resolution),
            target_bitrate_kbps: media_version.bitrate_kbps.min(8000),
            target_audio_codec: client.preferred_audio_codec(),
            target_channels: client.max_audio_channels,
            hw_accel_candidate: if options.has_gpu_accel {
                Some("auto".into())
            } else {
                None
            },
            burn_in_subtitles: false,
            reason: "Forced video transcode requested".into(),
        };
    }

    // 1. Bandwidth ceiling check
    let effective_bandwidth_cap = options.bandwidth_limit_kbps.or(client.max_bitrate_kbps);
    if let Some(cap) = effective_bandwidth_cap {
        if media_version.bitrate_kbps > cap {
            if is_4k && !options.has_gpu_accel {
                return prohibit_4k_cpu(&format!(
                    "Source bitrate ({} kbps) exceeds bandwidth limit ({} kbps)",
                    media_version.bitrate_kbps, cap
                ));
            }
            return StreamingDecision::FullTranscode {
                target_video_codec: client.preferred_video_codec(),
                target_resolution: media_version.resolution.min(client.max_resolution),
                target_bitrate_kbps: cap.saturating_sub(192).max(500),
                target_audio_codec: client.preferred_audio_codec(),
                target_channels: client.max_audio_channels,
                hw_accel_candidate: if options.has_gpu_accel {
                    Some("auto".into())
                } else {
                    None
                },
                burn_in_subtitles: false,
                reason: format!(
                    "Source bitrate ({} kbps) exceeds bandwidth ceiling ({} kbps)",
                    media_version.bitrate_kbps, cap
                ),
            };
        }
    }

    // 2. Resolution ceiling check
    if media_version.resolution > client.max_resolution {
        if is_4k && !options.has_gpu_accel {
            return prohibit_4k_cpu(&format!(
                "Source resolution ({}) exceeds client maximum ({})",
                media_version.resolution, client.max_resolution
            ));
        }
        return StreamingDecision::FullTranscode {
            target_video_codec: client.preferred_video_codec(),
            target_resolution: client.max_resolution,
            target_bitrate_kbps: media_version.bitrate_kbps.min(8000),
            target_audio_codec: client.preferred_audio_codec(),
            target_channels: client.max_audio_channels,
            hw_accel_candidate: if options.has_gpu_accel {
                Some("auto".into())
            } else {
                None
            },
            burn_in_subtitles: false,
            reason: format!(
                "Source resolution ({}) exceeds client maximum ({})",
                media_version.resolution, client.max_resolution
            ),
        };
    }

    // 3. Video codec support check
    if !client.supports_video_codec(&media_version.video_codec) {
        if is_4k && !options.has_gpu_accel {
            return prohibit_4k_cpu(&format!(
                "Video codec '{}' is not supported by client '{}'",
                media_version.video_codec, client.client_id
            ));
        }
        return StreamingDecision::FullTranscode {
            target_video_codec: client.preferred_video_codec(),
            target_resolution: media_version.resolution.min(client.max_resolution),
            target_bitrate_kbps: media_version.bitrate_kbps.min(8000),
            target_audio_codec: client.preferred_audio_codec(),
            target_channels: client.max_audio_channels,
            hw_accel_candidate: if options.has_gpu_accel {
                Some("auto".into())
            } else {
                None
            },
            burn_in_subtitles: false,
            reason: format!(
                "Video codec '{}' is not supported by client '{}'",
                media_version.video_codec, client.client_id
            ),
        };
    }

    // 4. HDR format support check
    if media_version.hdr.is_hdr() && !client.supports_hdr(&media_version.hdr) {
        if is_4k && !options.has_gpu_accel {
            return prohibit_4k_cpu(&format!(
                "HDR format '{}' unsupported by client '{}' (tonemapping required)",
                media_version.hdr, client.client_id
            ));
        }
        return StreamingDecision::FullTranscode {
            target_video_codec: client.preferred_video_codec(),
            target_resolution: media_version.resolution.min(client.max_resolution),
            target_bitrate_kbps: media_version.bitrate_kbps.min(8000),
            target_audio_codec: client.preferred_audio_codec(),
            target_channels: client.max_audio_channels,
            hw_accel_candidate: if options.has_gpu_accel {
                Some("auto".into())
            } else {
                None
            },
            burn_in_subtitles: false,
            reason: format!(
                "HDR format '{}' is unsupported by client '{}' (SDR tonemapping required)",
                media_version.hdr, client.client_id
            ),
        };
    }

    // 5. Subtitle track compatibility check
    if let Some(sub_idx) = options.selected_subtitle_index {
        if let Some(sub) = media_version
            .subtitle_streams
            .iter()
            .find(|s| s.stream_index == sub_idx)
        {
            if sub.codec.is_bitmap() && !client.supports_subtitle_codec(&sub.codec) {
                if is_4k && !options.has_gpu_accel {
                    return prohibit_4k_cpu(&format!(
                        "Bitmap subtitle format '{}' requires burn-in",
                        sub.codec
                    ));
                }
                return StreamingDecision::FullTranscode {
                    target_video_codec: client.preferred_video_codec(),
                    target_resolution: media_version.resolution.min(client.max_resolution),
                    target_bitrate_kbps: media_version.bitrate_kbps.min(8000),
                    target_audio_codec: client.preferred_audio_codec(),
                    target_channels: client.max_audio_channels,
                    hw_accel_candidate: if options.has_gpu_accel {
                        Some("auto".into())
                    } else {
                        None
                    },
                    burn_in_subtitles: true,
                    reason: format!(
                        "Bitmap subtitle format '{}' requires raster burn-in into video stream",
                        sub.codec
                    ),
                };
            }
        }
    }

    // 6. Audio stream compatibility check
    let selected_audio = if let Some(aud_idx) = options.selected_audio_index {
        media_version
            .audio_streams
            .iter()
            .find(|a| a.stream_index == aud_idx)
    } else {
        media_version
            .audio_streams
            .iter()
            .find(|a| a.is_default)
            .or_else(|| media_version.audio_streams.first())
    };

    let mut audio_transcode_needed = false;
    let mut audio_reason = String::new();
    let mut source_audio_codec = AudioCodec::Aac;

    if let Some(aud) = selected_audio {
        source_audio_codec = aud.codec.clone();
        let codec_supported = client.supports_audio_codec(&aud.codec);
        let channels_supported = aud.channels.count() <= client.max_audio_channels.count();

        if !codec_supported {
            audio_transcode_needed = true;
            audio_reason = format!(
                "Audio codec '{}' is unsupported by client '{}'",
                aud.codec, client.client_id
            );
        } else if !channels_supported {
            audio_transcode_needed = true;
            audio_reason = format!(
                "Audio channels ({} - {} channels) exceed client maximum ({} - {} channels)",
                aud.channels,
                aud.channels.count(),
                client.max_audio_channels,
                client.max_audio_channels.count()
            );
        }
    }

    // 7. Container compatibility check
    let container_supported = client.supports_container(&source_container);

    if container_supported && !audio_transcode_needed {
        // Stage 1: Direct Play
        StreamingDecision::DirectPlay {
            container: source_container,
        }
    } else if container_supported && audio_transcode_needed {
        // Stage 3: Audio Transcode Only (Container supported)
        StreamingDecision::AudioTranscode {
            source_audio_codec,
            target_audio_codec: client.preferred_audio_codec(),
            target_channels: client.max_audio_channels,
            container: source_container,
            reason: audio_reason,
        }
    } else if !container_supported && !audio_transcode_needed {
        // Stage 2: Direct Stream / Remux (Codecs supported, container incompatible)
        let target_container = client.preferred_container();
        StreamingDecision::DirectStream {
            source_container: source_container.clone(),
            target_container: target_container.clone(),
            reason: format!(
                "Container format '{}' is unsupported by client '{}'; remuxing video and audio to '{}'",
                source_container, client.client_id, target_container
            ),
        }
    } else {
        // Both container and audio are incompatible; audio transcode + remux
        let target_container = client.preferred_container();
        StreamingDecision::AudioTranscode {
            source_audio_codec: source_audio_codec.clone(),
            target_audio_codec: client.preferred_audio_codec(),
            target_channels: client.max_audio_channels,
            container: target_container.clone(),
            reason: format!(
                "Container '{}' and audio codec '{}' incompatible with client '{}'; remuxing to '{}' and transcoding audio",
                source_container, source_audio_codec, client.client_id, target_container
            ),
        }
    }
}
