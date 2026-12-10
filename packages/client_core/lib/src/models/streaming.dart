import '../playback/audio/audio_track_manager.dart';

enum PlaybackStrategy {
  directPlay,
  directStream,
  transcodeHls;

  static PlaybackStrategy fromString(String strategy) {
    switch (strategy.toLowerCase()) {
      case 'directplay':
      case 'direct_play':
        return PlaybackStrategy.directPlay;
      case 'directstream':
      case 'direct_stream':
      case 'remux':
        return PlaybackStrategy.directStream;
      case 'transcodehls':
      case 'transcode':
      case 'hls':
        return PlaybackStrategy.transcodeHls;
      default:
        return PlaybackStrategy.transcodeHls;
    }
  }

  String toJson() {
    switch (this) {
      case PlaybackStrategy.directPlay:
        return 'DirectPlay';
      case PlaybackStrategy.directStream:
        return 'DirectStream';
      case PlaybackStrategy.transcodeHls:
        return 'TranscodeHls';
    }
  }
}

class StreamQualityTier {
  final int tierIndex;
  final String label;
  final int width;
  final int height;
  final int bitrateBps;
  final int fps;

  const StreamQualityTier({
    required this.tierIndex,
    required this.label,
    required this.width,
    required this.height,
    required this.bitrateBps,
    required this.fps,
  });

  factory StreamQualityTier.fromJson(Map<String, dynamic> json) {
    return StreamQualityTier(
      tierIndex: (json['tier_index'] ?? json['tierIndex'] ?? 0) as int,
      label: json['label'] as String? ?? 'Auto',
      width: (json['width'] ?? 1920) as int,
      height: (json['height'] ?? 1080) as int,
      bitrateBps: (json['bitrate_bps'] ?? json['bitrateBps'] ?? 4000000) as int,
      fps: (json['fps'] ?? 30) as int,
    );
  }

  Map<String, dynamic> toJson() => {
        'tier_index': tierIndex,
        'label': label,
        'width': width,
        'height': height,
        'bitrate_bps': bitrateBps,
        'fps': fps,
      };
}

class SubtitleTrack {
  final int streamIndex;
  final String? trackId;
  final String language;
  final String? title;
  final bool isDefault;
  final bool isForced;
  final String? deliveryUrl;

  const SubtitleTrack({
    required this.streamIndex,
    this.trackId,
    required this.language,
    this.title,
    this.isDefault = false,
    this.isForced = false,
    this.deliveryUrl,
  });

  String get displayName {
    if (title != null && title!.isNotEmpty) return title!;
    final langUpper = language.toUpperCase();
    return isForced ? '$langUpper (Forced)' : langUpper;
  }

  factory SubtitleTrack.fromJson(Map<String, dynamic> json) {
    return SubtitleTrack(
      streamIndex: (json['stream_index'] ?? json['streamIndex'] ?? 0) as int,
      trackId: json['track_id'] as String? ?? json['trackId'] as String?,
      language: json['language'] as String? ?? 'und',
      title: json['title'] as String?,
      isDefault: json['is_default'] as bool? ?? json['isDefault'] as bool? ?? false,
      isForced: json['is_forced'] as bool? ?? json['isForced'] as bool? ?? false,
      deliveryUrl: json['delivery_url'] as String? ?? json['deliveryUrl'] as String?,
    );
  }
}

class PlaybackDecision {
  final PlaybackStrategy strategy;
  final String? transcodeReason;
  final String? directStreamUrl;
  final String? hlsMasterPlaylistUrl;
  final int? effectiveBitrateKbps;
  final List<StreamQualityTier> qualityLadder;
  final List<SubtitleTrack> subtitles;

  const PlaybackDecision({
    required this.strategy,
    this.transcodeReason,
    this.directStreamUrl,
    this.hlsMasterPlaylistUrl,
    this.effectiveBitrateKbps,
    this.qualityLadder = const [],
    this.subtitles = const [],
  });

  factory PlaybackDecision.fromJson(Map<String, dynamic> json) {
    final rawLadder = json['quality_ladder'] as List<dynamic>? ??
        json['qualityLadder'] as List<dynamic>? ??
        [];
    final rawSubtitles = json['subtitles'] as List<dynamic>? ?? [];

    var strategyStr = json['strategy'] as String?;
    var reason = json['transcode_reason'] as String? ?? json['transcodeReason'] as String?;

    final rawDecision = json['decision'];
    if (rawDecision is Map<String, dynamic>) {
      if (rawDecision.containsKey('DirectPlay')) {
        strategyStr ??= 'DirectPlay';
      } else if (rawDecision.containsKey('DirectStream')) {
        strategyStr ??= 'DirectStream';
        final ds = rawDecision['DirectStream'];
        if (ds is Map<String, dynamic>) {
          reason ??= ds['reason'] as String?;
        }
      } else if (rawDecision.containsKey('AudioTranscode')) {
        strategyStr ??= 'TranscodeHls';
        final at = rawDecision['AudioTranscode'];
        if (at is Map<String, dynamic>) {
          reason ??= at['reason'] as String?;
        }
      } else if (rawDecision.containsKey('FullTranscode')) {
        strategyStr ??= 'TranscodeHls';
        final ft = rawDecision['FullTranscode'];
        if (ft is Map<String, dynamic>) {
          reason ??= ft['reason'] as String?;
        }
      }
    }
    strategyStr ??= json['category'] as String? ?? 'TranscodeHls';

    return PlaybackDecision(
      strategy: PlaybackStrategy.fromString(strategyStr),
      transcodeReason: reason,
      directStreamUrl: json['direct_stream_url'] as String? ?? json['directStreamUrl'] as String?,
      hlsMasterPlaylistUrl: json['hls_master_playlist_url'] as String? ??
          json['hlsMasterPlaylistUrl'] as String? ??
          json['master_playlist_url'] as String?,
      effectiveBitrateKbps: (json['effective_bitrate_kbps'] as num?)?.toInt(),
      qualityLadder: rawLadder.map((t) => StreamQualityTier.fromJson(t as Map<String, dynamic>)).toList(),
      subtitles: rawSubtitles.map((s) => SubtitleTrack.fromJson(s as Map<String, dynamic>)).toList(),
    );
  }
}

class StreamingSession {
  final String sessionId;
  final String mediaId;
  final String versionId;
  final String profileId;
  final PlaybackStrategy strategy;
  final int selectedTierIndex;
  final int startPositionSeconds;
  final int durationSeconds;
  final int bitrateKbps;
  final String? directStreamUrl;
  final String? masterPlaylistUrl;
  final List<AudioStreamTrack> audioStreams;
  final List<SubtitleTrack> subtitleStreams;
  final int? selectedAudioIndex;
  final int? selectedSubtitleIndex;
  final DateTime startedAt;
  final DateTime lastHeartbeatAt;

  const StreamingSession({
    required this.sessionId,
    required this.mediaId,
    this.versionId = 'v1',
    required this.profileId,
    required this.strategy,
    required this.selectedTierIndex,
    required this.startPositionSeconds,
    this.durationSeconds = 0,
    this.bitrateKbps = 0,
    this.directStreamUrl,
    this.masterPlaylistUrl,
    this.audioStreams = const [],
    this.subtitleStreams = const [],
    this.selectedAudioIndex,
    this.selectedSubtitleIndex,
    required this.startedAt,
    required this.lastHeartbeatAt,
  });

  factory StreamingSession.fromJson(Map<String, dynamic> json) {
    final parsedDecision = json['decision'] is Map<String, dynamic>
        ? PlaybackDecision.fromJson(json)
        : null;
    final strategy = parsedDecision?.strategy ??
        PlaybackStrategy.fromString(json['strategy'] as String? ?? 'TranscodeHls');

    final rawAudio = json['audio_streams'] as List<dynamic>? ??
        json['audioStreams'] as List<dynamic>? ??
        [];
    final rawSubtitles = json['subtitle_streams'] as List<dynamic>? ??
        json['subtitleStreams'] as List<dynamic>? ??
        [];
    final startOffset = json['start_offset_secs'] ?? json['startOffsetSecs'];
    final startSecs = (json['start_position_seconds'] ??
            json['startPositionSeconds'] ??
            (startOffset is num ? startOffset.round() : 0)) as int;

    return StreamingSession(
      sessionId: json['session_id'] as String? ?? json['sessionId'] as String,
      mediaId: json['media_id'] as String? ?? json['mediaId'] as String,
      versionId: json['version_id'] as String? ?? json['versionId'] as String? ?? 'v1',
      profileId: json['profile_id'] as String? ?? json['profileId'] as String? ?? '',
      strategy: strategy,
      selectedTierIndex: (json['selected_tier_index'] ?? json['selectedTierIndex'] ?? 0) as int,
      startPositionSeconds: startSecs,
      durationSeconds: (json['duration_secs'] ?? json['durationSeconds'] ?? 0) as int,
      bitrateKbps: (json['bitrate_kbps'] ?? json['bitrateKbps'] ?? 0) as int,
      directStreamUrl: json['direct_stream_url'] as String? ?? json['directStreamUrl'] as String?,
      masterPlaylistUrl: json['master_playlist_url'] as String? ??
          json['masterPlaylistUrl'] as String? ??
          json['hls_master_playlist_url'] as String?,
      audioStreams: rawAudio
          .map((a) => AudioStreamTrack.fromJson(a as Map<String, dynamic>))
          .toList(),
      subtitleStreams: rawSubtitles
          .map((s) => SubtitleTrack.fromJson(s as Map<String, dynamic>))
          .toList(),
      selectedAudioIndex: (json['selected_audio_index'] as num?)?.toInt(),
      selectedSubtitleIndex: (json['selected_subtitle_index'] as num?)?.toInt(),
      startedAt: json['started_at'] != null
          ? DateTime.parse(json['started_at'] as String)
          : DateTime.now(),
      lastHeartbeatAt: json['last_heartbeat_at'] != null
          ? DateTime.parse(json['last_heartbeat_at'] as String)
          : DateTime.now(),
    );
  }
}
