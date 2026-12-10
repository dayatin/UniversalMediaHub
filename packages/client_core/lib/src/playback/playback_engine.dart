import 'dart:async';
import '../models/streaming.dart';
import 'audio/audio_track_manager.dart';

enum PlaybackEngineType {
  media3(label: 'AndroidX Media3 (ExoPlayer)'),
  avPlayer(label: 'Apple AVPlayer'),
  mpv(label: 'libmpv / media_kit'),
  mediaKit(label: 'media_kit (libmpv / Media3 / AVPlayer)'),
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

class PlaybackHardwareTelemetry {
  final PlaybackEngineType engineType;
  final bool hardwareAccelerated;
  final String hwdecMode;
  final String videoDecoder;
  final String? videoCodec;
  final String? audioCodec;
  final int? width;
  final int? height;
  final double? fps;
  final int droppedFrames;
  final bool buffering;

  const PlaybackHardwareTelemetry({
    required this.engineType,
    this.hardwareAccelerated = false,
    this.hwdecMode = 'auto-safe',
    this.videoDecoder = 'software',
    this.videoCodec,
    this.audioCodec,
    this.width,
    this.height,
    this.fps,
    this.droppedFrames = 0,
    this.buffering = false,
  });

  String get badgeLabel {
    final mode = hardwareAccelerated ? 'HW ($hwdecMode)' : 'SW';
    final res = (width != null && height != null && height! > 0) ? ' ${height}p' : '';
    final codec = videoCodec != null && videoCodec!.isNotEmpty ? ' • ${videoCodec!.toUpperCase()}' : '';
    return '$mode$res$codec';
  }
}

abstract class NativePlaybackBridge {
  PlaybackEngineType get engineType;

  Future<void> initialize();

  Future<void> loadSource(
    String url, {
    PlaybackStrategy strategy = PlaybackStrategy.transcodeHls,
    int startPositionSeconds = 0,
  });

  Future<void> loadSourceWithHeaders(
    String url, {
    Map<String, String> httpHeaders = const {},
    PlaybackStrategy strategy = PlaybackStrategy.transcodeHls,
    int startPositionSeconds = 0,
  }) =>
      loadSource(
        url,
        strategy: strategy,
        startPositionSeconds: startPositionSeconds,
      );

  Future<void> play();
  Future<void> pause();
  Future<void> seek(Duration position);
  Future<void> setPlaybackSpeed(double speed);
  Future<void> setVolume(double volume);

  Future<void> selectAudioTrack(String trackId) async {}
  Future<void> selectSubtitleTrack(
    String trackId, {
    String? externalUri,
    String? title,
    String? language,
  }) async {}
  Future<void> setHardwareDecoding(bool enabled) async {}

  Stream<Duration> get positionStream;
  Stream<PlaybackStatus> get statusStream;
  Stream<PlaybackHardwareTelemetry> get telemetryStream => const Stream.empty();
  Stream<List<AudioStreamTrack>> get audioTracksStream => const Stream.empty();
  Stream<List<SubtitleTrack>> get subtitleTracksStream => const Stream.empty();

  PlaybackHardwareTelemetry get currentTelemetry =>
      PlaybackHardwareTelemetry(engineType: engineType);
  Object? get nativeVideoController => null;

  Duration get currentPosition;
  Duration get duration;
  PlaybackStatus get currentStatus;

  Future<void> dispose();
}
