import 'dart:async';
import '../../models/streaming.dart';
import '../playback_engine.dart';

class Media3Diagnostics {
  final String decoderName;
  final String activeCodec;
  final bool isHardwareAccelerated;
  final bool isTunnelingEnabled;
  final int droppedFramesCount;
  final int bitrateBps;

  const Media3Diagnostics({
    required this.decoderName,
    required this.activeCodec,
    required this.isHardwareAccelerated,
    required this.isTunnelingEnabled,
    required this.droppedFramesCount,
    required this.bitrateBps,
  });

  factory Media3Diagnostics.fromJson(Map<String, dynamic> json) {
    return Media3Diagnostics(
      decoderName: json['decoder_name'] as String? ?? 'MediaCodec',
      activeCodec: json['active_codec'] as String? ?? 'hevc',
      isHardwareAccelerated: json['is_hardware_accelerated'] as bool? ?? true,
      isTunnelingEnabled: json['is_tunneling_enabled'] as bool? ?? false,
      droppedFramesCount: (json['dropped_frames_count'] ?? 0) as int,
      bitrateBps: (json['bitrate_bps'] ?? 0) as int,
    );
  }
}

abstract class Media3PlatformChannel {
  Future<int> createSurfaceTexture();
  Future<void> releaseSurfaceTexture(int textureId);
  Future<void> setMediaSource(int textureId, String url, int startPositionMs, Map<String, dynamic> params);
  Future<void> play(int textureId);
  Future<void> pause(int textureId);
  Future<void> seek(int textureId, int positionMs);
  Future<void> setSpeed(int textureId, double speed);
  Future<void> setVolume(int textureId, double volume);
  Future<Media3Diagnostics> getDiagnostics(int textureId);
}

class SimulatedMedia3PlatformChannel implements Media3PlatformChannel {
  int _nextTextureId = 100;
  final Map<int, String> _sources = {};
  final Map<int, bool> _playing = {};
  final Map<int, int> _positions = {};

  @override
  Future<int> createSurfaceTexture() async {
    return _nextTextureId++;
  }

  @override
  Future<void> releaseSurfaceTexture(int textureId) async {
    _sources.remove(textureId);
    _playing.remove(textureId);
    _positions.remove(textureId);
  }

  @override
  Future<void> setMediaSource(
    int textureId,
    String url,
    int startPositionMs,
    Map<String, dynamic> params,
  ) async {
    _sources[textureId] = url;
    _positions[textureId] = startPositionMs;
    _playing[textureId] = false;
  }

  @override
  Future<void> play(int textureId) async {
    _playing[textureId] = true;
  }

  @override
  Future<void> pause(int textureId) async {
    _playing[textureId] = false;
  }

  @override
  Future<void> seek(int textureId, int positionMs) async {
    _positions[textureId] = positionMs;
  }

  @override
  Future<void> setSpeed(int textureId, double speed) async {}

  @override
  Future<void> setVolume(int textureId, double volume) async {}

  @override
  Future<Media3Diagnostics> getDiagnostics(int textureId) async {
    return const Media3Diagnostics(
      decoderName: 'c2.android.hevc.decoder',
      activeCodec: 'hevc',
      isHardwareAccelerated: true,
      isTunnelingEnabled: true,
      droppedFramesCount: 0,
      bitrateBps: 8000000,
    );
  }
}

class Media3PlaybackBridge implements NativePlaybackBridge {
  final Media3PlatformChannel channel;

  @override
  PlaybackEngineType get engineType => PlaybackEngineType.media3;

  int? _textureId;
  PlaybackStatus _status = PlaybackStatus.idle;
  Duration _position = Duration.zero;
  final Duration _duration = const Duration(seconds: 3600);
  Timer? _positionTicker;
  double _speed = 1.0;
  double _volume = 1.0;

  final StreamController<Duration> _positionController = StreamController<Duration>.broadcast();
  final StreamController<PlaybackStatus> _statusController = StreamController<PlaybackStatus>.broadcast();

  Media3PlaybackBridge({Media3PlatformChannel? channel})
      : channel = channel ?? SimulatedMedia3PlatformChannel();

  int? get textureId => _textureId;

  @override
  Duration get currentPosition => _position;

  @override
  Duration get duration => _duration;

  @override
  PlaybackStatus get currentStatus => _status;

  @override
  Stream<Duration> get positionStream => _positionController.stream;

  @override
  Stream<PlaybackStatus> get statusStream => _statusController.stream;

  @override
  Future<void> initialize() async {
    _textureId = await channel.createSurfaceTexture();
    _setStatus(PlaybackStatus.idle);
  }

  @override
  Future<void> loadSource(
    String url, {
    PlaybackStrategy strategy = PlaybackStrategy.transcodeHls,
    int startPositionSeconds = 0,
  }) async {
    if (_textureId == null) {
      await initialize();
    }

    _setStatus(PlaybackStatus.buffering);
    _position = Duration(seconds: startPositionSeconds);

    await channel.setMediaSource(
      _textureId!,
      url,
      startPositionSeconds * 1000,
      {
        'strategy': strategy.toJson(),
        'hardware_acceleration': true,
        'prefer_hevc': true,
        'min_buffer_ms': 15000,
        'max_buffer_ms': 50000,
      },
    );

    _setStatus(PlaybackStatus.ready);
  }

  @override
  Future<void> play() async {
    if (_textureId == null) return;
    await channel.play(_textureId!);
    _setStatus(PlaybackStatus.playing);
    _startPositionTicker();
  }

  @override
  Future<void> pause() async {
    if (_textureId == null) return;
    await channel.pause(_textureId!);
    _positionTicker?.cancel();
    _setStatus(PlaybackStatus.paused);
  }

  @override
  Future<void> seek(Duration position) async {
    if (_textureId == null) return;
    _position = position;
    await channel.seek(_textureId!, position.inMilliseconds);
    _positionController.add(_position);
  }

  @override
  Future<void> setPlaybackSpeed(double speed) async {
    if (_textureId == null) return;
    _speed = speed.clamp(0.25, 4.0);
    await channel.setSpeed(_textureId!, _speed);
  }

  @override
  Future<void> setVolume(double volume) async {
    if (_textureId == null) return;
    _volume = volume.clamp(0.0, 1.0);
    await channel.setVolume(_textureId!, _volume);
  }

  Future<Media3Diagnostics?> getDiagnostics() async {
    if (_textureId == null) return null;
    return channel.getDiagnostics(_textureId!);
  }

  void _startPositionTicker() {
    _positionTicker?.cancel();
    _positionTicker = Timer.periodic(const Duration(milliseconds: 500), (_) {
      if (_status == PlaybackStatus.playing) {
        _position += Duration(milliseconds: (500 * _speed).round());
        if (_position >= _duration) {
          _position = _duration;
          _positionTicker?.cancel();
          _setStatus(PlaybackStatus.ended);
        }
        _positionController.add(_position);
      }
    });
  }

  void _setStatus(PlaybackStatus status) {
    _status = status;
    _statusController.add(status);
  }

  @override
  Future<void> dispose() async {
    _positionTicker?.cancel();
    if (_textureId != null) {
      await channel.releaseSurfaceTexture(_textureId!);
      _textureId = null;
    }
    await _positionController.close();
    await _statusController.close();
  }
}
