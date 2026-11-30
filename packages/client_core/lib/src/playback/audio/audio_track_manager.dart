import 'dart:async';

class AudioStreamTrack {
  final int streamIndex;
  final String codec;
  final int channels;
  final String language;
  final String? title;
  final bool isDefault;
  final bool isPassthroughSupported;

  const AudioStreamTrack({
    required this.streamIndex,
    required this.codec,
    required this.channels,
    required this.language,
    this.title,
    this.isDefault = false,
    this.isPassthroughSupported = false,
  });

  String get channelLayout {
    switch (channels) {
      case 1:
        return 'Mono';
      case 2:
        return 'Stereo';
      case 6:
        return '5.1 Surround';
      case 8:
        return '7.1 Surround';
      default:
        return '$channels Channels';
    }
  }

  String get displayName {
    if (title != null && title!.isNotEmpty) return title!;
    final langUpper = language.toUpperCase();
    final codecUpper = codec.toUpperCase();
    return '$langUpper • $codecUpper ($channelLayout)';
  }

  factory AudioStreamTrack.fromJson(Map<String, dynamic> json) {
    return AudioStreamTrack(
      streamIndex: (json['stream_index'] ?? json['streamIndex'] ?? 0) as int,
      codec: json['codec'] as String? ?? 'aac',
      channels: (json['channels'] ?? 2) as int,
      language: json['language'] as String? ?? 'und',
      title: json['title'] as String?,
      isDefault: json['is_default'] as bool? ?? json['isDefault'] as bool? ?? false,
      isPassthroughSupported: json['is_passthrough_supported'] as bool? ?? false,
    );
  }

  Map<String, dynamic> toJson() => {
        'stream_index': streamIndex,
        'codec': codec,
        'channels': channels,
        'language': language,
        'title': title,
        'is_default': isDefault,
        'is_passthrough_supported': isPassthroughSupported,
      };
}

class AudioTrackManager {
  List<AudioStreamTrack> _tracks = [];
  AudioStreamTrack? _selectedTrack;
  final StreamController<AudioStreamTrack?> _trackChangeController =
      StreamController<AudioStreamTrack?>.broadcast();

  List<AudioStreamTrack> get tracks => List.unmodifiable(_tracks);
  AudioStreamTrack? get selectedTrack => _selectedTrack;
  Stream<AudioStreamTrack?> get trackChangeStream => _trackChangeController.stream;

  void loadTracks(List<AudioStreamTrack> tracks) {
    _tracks = List.from(tracks);
    if (_tracks.isNotEmpty) {
      _selectedTrack = _tracks.firstWhere(
        (t) => t.isDefault,
        orElse: () => _tracks.first,
      );
    } else {
      _selectedTrack = null;
    }
    _trackChangeController.add(_selectedTrack);
  }

  bool selectTrack(int streamIndex) {
    final candidate = _tracks.cast<AudioStreamTrack?>().firstWhere(
          (t) => t?.streamIndex == streamIndex,
          orElse: () => null,
        );
    if (candidate != null) {
      _selectedTrack = candidate;
      _trackChangeController.add(_selectedTrack);
      return true;
    }
    return false;
  }

  void dispose() {
    _trackChangeController.close();
  }
}
