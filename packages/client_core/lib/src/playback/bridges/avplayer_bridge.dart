import 'dart:async';
import '../../models/streaming.dart';
import '../playback_engine.dart';

class AvPlayerAirPlayInfo {
  final bool isAirPlayActive;
  final String? externalDeviceName;

  const AvPlayerAirPlayInfo({
    required this.isAirPlayActive,
    this.externalDeviceName,
  });
}

abstract class AvPlayerPlatformChannel {
  Future<void> initializePlayer();
  Future<void> setMediaUrl(String url, int startPositionMs, bool allowsAirPlay);
  Future<void> play();
  Future<void> pause();
  Future<void> seek(int positionMs);
  Future<void> setRate(double rate);
  Future<void> setVolume(double volume);
  Future<AvPlayerAirPlayInfo> getAirPlayStatus();
  Future<void> dispose();
}

class SimulatedAvPlayerPlatformChannel implements AvPlayerPlatformChannel {
  bool _isPlaying = false;
  int _positionMs = 0;
  bool _airPlayActive = false;
  String? _airPlayDevice;

  bool get isPlaying => _isPlaying;
  int get positionMs => _positionMs;

  @override
  Future<void> initializePlayer() async {}

  @override
  Future<void> setMediaUrl(String url, int startPositionMs, bool allowsAirPlay) async {
    _positionMs = startPositionMs;
    _isPlaying = false;
  }

  @override
  Future<void> play() async {
    _isPlaying = true;
  }

  @override
  Future<void> pause() async {
    _isPlaying = false;
  }

  @override
  Future<void> seek(int positionMs) async {
    _positionMs = positionMs;
  }

  @override
  Future<void> setRate(double rate) async {}

  @override
  Future<void> setVolume(double volume) async {}

  @override
  Future<AvPlayerAirPlayInfo> getAirPlayStatus() async {
    return AvPlayerAirPlayInfo(
      isAirPlayActive: _airPlayActive,
      externalDeviceName: _airPlayDevice,
    );
  }

  void simulateAirPlayConnection(bool active, [String? device]) {
    _airPlayActive = active;
    _airPlayDevice = device;
  }

  @override
  Future<void> dispose() async {}
}

class AvPlayerPlaybackBridge implements NativePlaybackBridge {
  final AvPlayerPlatformChannel channel;

  @override
  PlaybackEngineType get engineType => PlaybackEngineType.avPlayer;

  PlaybackStatus _status = PlaybackStatus.idle;
  Duration _position = Duration.zero;
  final Duration _duration = const Duration(seconds: 3600);
  Timer? _positionTicker;
  double _rate = 1.0;
  double _volume = 1.0;
  final bool _allowsAirPlay;

  final StreamController<Duration> _positionController = StreamController<Duration>.broadcast();
  final StreamController<PlaybackStatus> _statusController = StreamController<PlaybackStatus>.broadcast();

  AvPlayerPlaybackBridge({
    AvPlayerPlatformChannel? channel,
    this._allowsAirPlay = true,
  })  : channel = channel ?? SimulatedAvPlayerPlatformChannel();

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

  bool get allowsAirPlay => _allowsAirPlay;

  @override
  Future<void> initialize() async {
    await channel.initializePlayer();
    _setStatus(PlaybackStatus.idle);
  }

  @override
  Future<void> loadSource(
    String url, {
    PlaybackStrategy strategy = PlaybackStrategy.transcodeHls,
    int startPositionSeconds = 0,
  }) async {
    _setStatus(PlaybackStatus.buffering);
    _position = Duration(seconds: startPositionSeconds);

    await channel.setMediaUrl(url, startPositionSeconds * 1000, _allowsAirPlay);
    _setStatus(PlaybackStatus.ready);
  }

  @override
  Future<void> play() async {
    await channel.play();
    _setStatus(PlaybackStatus.playing);
    _startPositionTicker();
  }

  @override
  Future<void> pause() async {
    await channel.pause();
    _positionTicker?.cancel();
    _setStatus(PlaybackStatus.paused);
  }

  @override
  Future<void> seek(Duration position) async {
    _position = position;
    await channel.seek(position.inMilliseconds);
    _positionController.add(_position);
  }

  @override
  Future<void> setPlaybackSpeed(double speed) async {
    _rate = speed.clamp(0.25, 4.0);
    await channel.setRate(_rate);
  }

  @override
  Future<void> setVolume(double volume) async {
    _volume = volume.clamp(0.0, 1.0);
    await channel.setVolume(_volume);
  }

  Future<AvPlayerAirPlayInfo> getAirPlayStatus() => channel.getAirPlayStatus();

  void _startPositionTicker() {
    _positionTicker?.cancel();
    _positionTicker = Timer.periodic(const Duration(milliseconds: 500), (_) {
      if (_status == PlaybackStatus.playing) {
        _position += Duration(milliseconds: (500 * _rate).round());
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
    await channel.dispose();
    await _positionController.close();
    await _statusController.close();
  }
}
