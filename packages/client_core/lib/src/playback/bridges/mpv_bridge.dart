import 'dart:async';
import '../../models/streaming.dart';
import '../playback_engine.dart';

class MpvHardwareInfo {
  final String hwdecApi;
  final String videoOutput;
  final bool isHardwareAccelerated;
  final int droppedFrames;

  const MpvHardwareInfo({
    required this.hwdecApi,
    required this.videoOutput,
    required this.isHardwareAccelerated,
    required this.droppedFrames,
  });
}

abstract class MpvPlatformChannel {
  Future<void> initializeMpv({required String hwdec, required String vo});
  Future<void> loadFile(String url, int startPositionMs);
  Future<void> play();
  Future<void> pause();
  Future<void> seek(int positionMs);
  Future<void> setSpeed(double speed);
  Future<void> setVolume(double volume);
  Future<MpvHardwareInfo> getHardwareInfo();
  Future<void> dispose();
}

class SimulatedMpvPlatformChannel implements MpvPlatformChannel {
  bool _isPlaying = false;
  int _positionMs = 0;
  String _hwdec = 'd3d11va';

  bool get isPlaying => _isPlaying;
  int get positionMs => _positionMs;

  @override
  Future<void> initializeMpv({required String hwdec, required String vo}) async {
    _hwdec = hwdec;
  }

  @override
  Future<void> loadFile(String url, int startPositionMs) async {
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
  Future<void> setSpeed(double speed) async {}

  @override
  Future<void> setVolume(double volume) async {}

  @override
  Future<MpvHardwareInfo> getHardwareInfo() async {
    return MpvHardwareInfo(
      hwdecApi: _hwdec,
      videoOutput: 'gpu-next',
      isHardwareAccelerated: true,
      droppedFrames: 0,
    );
  }

  @override
  Future<void> dispose() async {}
}

class MpvPlaybackBridge implements NativePlaybackBridge {
  final MpvPlatformChannel channel;

  @override
  PlaybackEngineType get engineType => PlaybackEngineType.mpv;

  PlaybackStatus _status = PlaybackStatus.idle;
  Duration _position = Duration.zero;
  final Duration _duration = const Duration(seconds: 3600);
  Timer? _positionTicker;
  double _speed = 1.0;
  double _volume = 1.0;

  final StreamController<Duration> _positionController = StreamController<Duration>.broadcast();
  final StreamController<PlaybackStatus> _statusController = StreamController<PlaybackStatus>.broadcast();

  MpvPlaybackBridge({MpvPlatformChannel? channel})
      : channel = channel ?? SimulatedMpvPlatformChannel();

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
    await channel.initializeMpv(hwdec: 'auto-safe', vo: 'gpu-next');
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

    await channel.loadFile(url, startPositionSeconds * 1000);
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
    _speed = speed.clamp(0.25, 4.0);
    await channel.setSpeed(_speed);
  }

  @override
  Future<void> setVolume(double volume) async {
    _volume = volume.clamp(0.0, 1.0);
    await channel.setVolume(_volume);
  }

  Future<MpvHardwareInfo> getHardwareInfo() => channel.getHardwareInfo();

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
    await channel.dispose();
    await _positionController.close();
    await _statusController.close();
  }
}
