import 'dart:async';
import '../models/streaming.dart';

enum PlaybackEngineType {
  media3(label: 'AndroidX Media3 (ExoPlayer)'),
  avPlayer(label: 'Apple AVPlayer'),
  mpv(label: 'libmpv / media_kit'),
  simulated(label: 'Simulation / Test Engine');

  final String label;
  const PlaybackEngineType({required this.label});
}

enum PlaybackStatus {
  idle,
  buffering,
  ready,
  playing,
  paused,
  ended,
  error;

  bool get isActive => this == PlaybackStatus.playing || this == PlaybackStatus.buffering;
}

abstract class NativePlaybackBridge {
  PlaybackEngineType get engineType;

  Future<void> initialize();

  Future<void> loadSource(
    String url, {
    PlaybackStrategy strategy = PlaybackStrategy.transcodeHls,
    int startPositionSeconds = 0,
  });

  Future<void> play();
  Future<void> pause();
  Future<void> seek(Duration position);
  Future<void> setPlaybackSpeed(double speed);
  Future<void> setVolume(double volume);

  Stream<Duration> get positionStream;
  Stream<PlaybackStatus> get statusStream;

  Duration get currentPosition;
  Duration get duration;
  PlaybackStatus get currentStatus;

  Future<void> dispose();
}
