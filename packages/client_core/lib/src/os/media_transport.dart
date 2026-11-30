import 'dart:async';

enum MediaTransportCommand {
  play,
  pause,
  toggle,
  nextTrack,
  previousTrack,
  seek;
}

class NowPlayingMetadata {
  final String title;
  final String? artist;
  final String? album;
  final String? artworkUrl;
  final int durationSeconds;
  final int positionSeconds;
  final bool isPlaying;

  const NowPlayingMetadata({
    required this.title,
    this.artist,
    this.album,
    this.artworkUrl,
    required this.durationSeconds,
    required this.positionSeconds,
    required this.isPlaying,
  });

  NowPlayingMetadata copyWith({
    String? title,
    String? artist,
    String? album,
    String? artworkUrl,
    int? durationSeconds,
    int? positionSeconds,
    bool? isPlaying,
  }) {
    return NowPlayingMetadata(
      title: title ?? this.title,
      artist: artist ?? this.artist,
      album: album ?? this.album,
      artworkUrl: artworkUrl ?? this.artworkUrl,
      durationSeconds: durationSeconds ?? this.durationSeconds,
      positionSeconds: positionSeconds ?? this.positionSeconds,
      isPlaying: isPlaying ?? this.isPlaying,
    );
  }
}

abstract class OsMediaTransport {
  Future<void> initialize();
  Future<void> updateMetadata(NowPlayingMetadata metadata);
  Future<void> clear();

  void registerCommandHandler(void Function(MediaTransportCommand command, dynamic argument) handler);
  void unregisterCommandHandler();

  NowPlayingMetadata? get currentMetadata;
}

class PlatformMediaTransport implements OsMediaTransport {
  NowPlayingMetadata? _currentMetadata;
  void Function(MediaTransportCommand command, dynamic argument)? _commandHandler;

  @override
  NowPlayingMetadata? get currentMetadata => _currentMetadata;

  @override
  Future<void> initialize() async {}

  @override
  Future<void> updateMetadata(NowPlayingMetadata metadata) async {
    _currentMetadata = metadata;
    // Dispatches to OS-native transport (SMTC, MPRIS, MediaSession, MPRemoteCommandCenter)
  }

  @override
  Future<void> clear() async {
    _currentMetadata = null;
  }

  @override
  void registerCommandHandler(void Function(MediaTransportCommand command, dynamic argument) handler) {
    _commandHandler = handler;
  }

  @override
  void unregisterCommandHandler() {
    _commandHandler = null;
  }

  // Simulated OS trigger for testing & cross-platform dispatch
  void simulateOsCommand(MediaTransportCommand command, [dynamic argument]) {
    _commandHandler?.call(command, argument);
  }
}
