import 'dart:async';
import '../models/streaming.dart';
import 'playback_engine.dart';

class SimulatedPlaybackBridge implements NativePlaybackBridge {
  @override
  final PlaybackEngineType engineType;

  PlaybackStatus _status = PlaybackStatus.idle;
  Duration _position = Duration.zero;
  final Duration _duration = const Duration(seconds: 3600);
  double _speed = 1.0;
  double _volume = 1.0;
  String? _loadedUrl;
  Timer? _ticker;

  final StreamController<Duration> _positionController = StreamController<Duration>.broadcast();
  final StreamController<PlaybackStatus> _statusController = StreamController<PlaybackStatus>.broadcast();

  SimulatedPlaybackBridge({this.engineType = PlaybackEngineType.simulated});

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

  String? get loadedUrl => _loadedUrl;
  double get currentSpeed => _speed;
  double get currentVolume => _volume;

  @override
  Future<void> initialize() async {
    _setStatus(PlaybackStatus.idle);
  }

  @override
  Future<void> loadSource(
    String url, {
    PlaybackStrategy strategy = PlaybackStrategy.transcodeHls,
    int startPositionSeconds = 0,
  }) async {
    _loadedUrl = url;
    _position = Duration(seconds: startPositionSeconds);
    _setStatus(PlaybackStatus.buffering);
    await Future.delayed(const Duration(milliseconds: 50));
    _setStatus(PlaybackStatus.ready);
  }

  @override
  Future<void> play() async {
    if (_status == PlaybackStatus.ready || _status == PlaybackStatus.paused) {
      _setStatus(PlaybackStatus.playing);
      _startTicker();
    }
  }

  @override
  Future<void> pause() async {
    if (_status == PlaybackStatus.playing) {
      _ticker?.cancel();
      _setStatus(PlaybackStatus.paused);
    }
  }

  @override
  Future<void> seek(Duration position) async {
    _position = position;
    _positionController.add(_position);
  }

  @override
  Future<void> setPlaybackSpeed(double speed) async {
    _speed = speed.clamp(0.25, 4.0);
  }

  @override
  Future<void> setVolume(double volume) async {
    _volume = volume.clamp(0.0, 1.0);
  }

  void _startTicker() {
    _ticker?.cancel();
    _ticker = Timer.periodic(const Duration(milliseconds: 500), (_) {
      if (_status == PlaybackStatus.playing) {
        _position += Duration(milliseconds: (500 * _speed).round());
        if (_position >= _duration) {
          _position = _duration;
          _ticker?.cancel();
          _setStatus(PlaybackStatus.ended);
        }
        _positionController.add(_position);
      }
    });
  }

  void _setStatus(PlaybackStatus s) {
    _status = s;
    _statusController.add(s);
  }

  @override
  Future<void> dispose() async {
    _ticker?.cancel();
    await _positionController.close();
    await _statusController.close();
  }
}
