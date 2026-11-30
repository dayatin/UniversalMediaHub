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
  final String language;
  final String? title;
  final bool isDefault;
  final bool isForced;
  final String? deliveryUrl;

  const SubtitleTrack({
    required this.streamIndex,
    required this.language,
    this.title,
    this.isDefault = false,
    this.isForced = false,
    this.deliveryUrl,
  });

  factory SubtitleTrack.fromJson(Map<String, dynamic> json) {
    return SubtitleTrack(
      streamIndex: (json['stream_index'] ?? json['streamIndex'] ?? 0) as int,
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
  final List<StreamQualityTier> qualityLadder;
  final List<SubtitleTrack> subtitles;

  const PlaybackDecision({
    required this.strategy,
    this.transcodeReason,
    this.directStreamUrl,
    this.hlsMasterPlaylistUrl,
    this.qualityLadder = const [],
    this.subtitles = const [],
  });

  factory PlaybackDecision.fromJson(Map<String, dynamic> json) {
    final rawLadder = json['quality_ladder'] as List<dynamic>? ??
        json['qualityLadder'] as List<dynamic>? ??
        [];
    final rawSubtitles = json['subtitles'] as List<dynamic>? ?? [];

    return PlaybackDecision(
      strategy: PlaybackStrategy.fromString(json['strategy'] as String? ?? 'TranscodeHls'),
      transcodeReason: json['transcode_reason'] as String? ?? json['transcodeReason'] as String?,
      directStreamUrl: json['direct_stream_url'] as String? ?? json['directStreamUrl'] as String?,
      hlsMasterPlaylistUrl: json['hls_master_playlist_url'] as String? ?? json['hlsMasterPlaylistUrl'] as String?,
      qualityLadder: rawLadder.map((t) => StreamQualityTier.fromJson(t as Map<String, dynamic>)).toList(),
      subtitles: rawSubtitles.map((s) => SubtitleTrack.fromJson(s as Map<String, dynamic>)).toList(),
    );
  }
}

class StreamingSession {
  final String sessionId;
  final String mediaId;
  final String profileId;
  final PlaybackStrategy strategy;
  final int selectedTierIndex;
  final int startPositionSeconds;
  final DateTime startedAt;
  final DateTime lastHeartbeatAt;

  const StreamingSession({
    required this.sessionId,
    required this.mediaId,
    required this.profileId,
    required this.strategy,
    required this.selectedTierIndex,
    required this.startPositionSeconds,
    required this.startedAt,
    required this.lastHeartbeatAt,
  });

  factory StreamingSession.fromJson(Map<String, dynamic> json) {
    return StreamingSession(
      sessionId: json['session_id'] as String? ?? json['sessionId'] as String,
      mediaId: json['media_id'] as String? ?? json['mediaId'] as String,
      profileId: json['profile_id'] as String? ?? json['profileId'] as String,
      strategy: PlaybackStrategy.fromString(json['strategy'] as String? ?? 'TranscodeHls'),
      selectedTierIndex: (json['selected_tier_index'] ?? json['selectedTierIndex'] ?? 0) as int,
      startPositionSeconds: (json['start_position_seconds'] ?? json['startPositionSeconds'] ?? 0) as int,
      startedAt: json['started_at'] != null
          ? DateTime.parse(json['started_at'] as String)
          : DateTime.now(),
      lastHeartbeatAt: json['last_heartbeat_at'] != null
          ? DateTime.parse(json['last_heartbeat_at'] as String)
          : DateTime.now(),
    );
  }
}
