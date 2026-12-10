import 'dart:async';
import 'package:media_kit/media_kit.dart' as mk;
import 'package:media_kit_video/media_kit_video.dart' as mkv;
import '../../models/streaming.dart';
import '../audio/audio_track_manager.dart';
import '../playback_engine.dart';

/// Production cross-platform native playback engine backed by `media_kit` (libmpv / Media3 / AVPlayer).
///
/// Supports Direct Play (`.mkv` HEVC/10-bit, `.mp4`, `.mov`), adaptive HLS streams with custom HTTP
/// bearer authentication headers, real-time audio/subtitle track switching, hardware-accelerated
/// decoding (`auto-safe` / D3D11VA / VA-API / MediaCodec / VideoToolbox), and video texture output
/// via [videoController].
class MediaKitPlaybackBridge extends NativePlaybackBridge {
  final bool enableHardwareAcceleration;
  final mk.PlayerConfiguration? playerConfiguration;

  mk.Player? _player;
  mkv.VideoController? _videoController;

  PlaybackStatus _status = PlaybackStatus.idle;
  Duration _position = Duration.zero;
  Duration _duration = Duration.zero;
  bool _hwEnabled;
  String? _lastError;
  late PlaybackHardwareTelemetry _telemetry;

  final List<StreamSubscription<dynamic>> _subscriptions = [];
  Timer? _telemetryTimer;

  final _positionController = StreamController<Duration>.broadcast();
  final _statusController = StreamController<PlaybackStatus>.broadcast();
  final _telemetryController = StreamController<PlaybackHardwareTelemetry>.broadcast();
  final _audioTracksController = StreamController<List<AudioStreamTrack>>.broadcast();
  final _subtitleTracksController = StreamController<List<SubtitleTrack>>.broadcast();

  MediaKitPlaybackBridge({
    this.enableHardwareAcceleration = true,
    this.playerConfiguration,
  }) : _hwEnabled = enableHardwareAcceleration {
    _telemetry = PlaybackHardwareTelemetry(
      engineType: PlaybackEngineType.mediaKit,
      hardwareAccelerated: _hwEnabled,
      hwdecMode: _hwEnabled ? 'auto-safe' : 'no',
      videoDecoder: _hwEnabled ? 'hwdec-auto' : 'software',
    );
  }

  @override
  PlaybackEngineType get engineType => PlaybackEngineType.mediaKit;

  mk.Player? get player => _player;
  mkv.VideoController? get videoController => _videoController;
  String? get lastError => _lastError;

  @override
  Object? get nativeVideoController => _videoController;

  @override
  Stream<Duration> get positionStream => _positionController.stream;

  @override
  Stream<PlaybackStatus> get statusStream => _statusController.stream;

  @override
  Stream<PlaybackHardwareTelemetry> get telemetryStream => _telemetryController.stream;

  @override
  Stream<List<AudioStreamTrack>> get audioTracksStream => _audioTracksController.stream;

  @override
  Stream<List<SubtitleTrack>> get subtitleTracksStream => _subtitleTracksController.stream;

  @override
  PlaybackHardwareTelemetry get currentTelemetry => _telemetry;

  @override
  Duration get currentPosition => _position;

  @override
  Duration get duration => _duration;

  @override
  PlaybackStatus get currentStatus => _status;

  void _setStatus(PlaybackStatus next) {
    _status = next;
    if (!_statusController.isClosed) {
      _statusController.add(next);
    }
  }

  void _emitTelemetry(PlaybackHardwareTelemetry next) {
    _telemetry = next;
    if (!_telemetryController.isClosed) {
      _telemetryController.add(next);
    }
  }

  @override
  Future<void> initialize() async {
    if (_player != null) return;

    final config = playerConfiguration ??
        const mk.PlayerConfiguration(
          title: 'Universal Media Hub',
          bufferSize: 64 * 1024 * 1024,
        );

    final player = mk.Player(configuration: config);
    final platform = player.platform;
    if (platform is mk.NativePlayer) {
      await _configureNativePlayer(platform);
    }

    final videoController = mkv.VideoController(
      player,
      configuration: mkv.VideoControllerConfiguration(
        enableHardwareAcceleration: _hwEnabled,
      ),
    );

    _player = player;
    _videoController = videoController;

    _subscriptions.add(
      player.stream.position.listen((pos) {
        _position = pos;
        if (!_positionController.isClosed) {
          _positionController.add(pos);
        }
      }),
    );

    _subscriptions.add(
      player.stream.duration.listen((dur) {
        _duration = dur;
      }),
    );

    _subscriptions.add(
      player.stream.playing.listen((playing) {
        if (playing) {
          _setStatus(PlaybackStatus.playing);
        } else if (_status == PlaybackStatus.playing || _status == PlaybackStatus.buffering) {
          _setStatus(PlaybackStatus.paused);
        }
      }),
    );

    _subscriptions.add(
      player.stream.buffering.listen((isBuffering) {
        _emitTelemetry(
          PlaybackHardwareTelemetry(
            engineType: PlaybackEngineType.mediaKit,
            hardwareAccelerated: _telemetry.hardwareAccelerated,
            hwdecMode: _telemetry.hwdecMode,
            videoDecoder: _telemetry.videoDecoder,
            videoCodec: _telemetry.videoCodec,
            audioCodec: _telemetry.audioCodec,
            width: _telemetry.width,
            height: _telemetry.height,
            fps: _telemetry.fps,
            droppedFrames: _telemetry.droppedFrames,
            buffering: isBuffering,
          ),
        );
        if (isBuffering && _status != PlaybackStatus.idle) {
          _setStatus(PlaybackStatus.buffering);
        } else if (!isBuffering && _status == PlaybackStatus.buffering) {
          _setStatus(player.state.playing ? PlaybackStatus.playing : PlaybackStatus.paused);
        }
      }),
    );

    _subscriptions.add(
      player.stream.completed.listen((completed) {
        if (completed) {
          _setStatus(PlaybackStatus.ended);
        }
      }),
    );

    _subscriptions.add(
      player.stream.error.listen((err) {
        if (err.isNotEmpty) {
          _lastError = err;
          _setStatus(PlaybackStatus.error);
        }
      }),
    );

    _subscriptions.add(
      player.stream.tracks.listen((tracks) {
        _publishTracks(tracks);
      }),
    );

    _subscriptions.add(
      player.stream.videoParams.listen((vp) {
        _emitTelemetry(
          PlaybackHardwareTelemetry(
            engineType: PlaybackEngineType.mediaKit,
            hardwareAccelerated: _telemetry.hardwareAccelerated,
            hwdecMode: _telemetry.hwdecMode,
            videoDecoder: _telemetry.videoDecoder,
            videoCodec: _telemetry.videoCodec,
            audioCodec: _telemetry.audioCodec,
            width: vp.w ?? _telemetry.width,
            height: vp.h ?? _telemetry.height,
            fps: _telemetry.fps,
            droppedFrames: _telemetry.droppedFrames,
            buffering: _telemetry.buffering,
          ),
        );
      }),
    );

    _telemetryTimer = Timer.periodic(const Duration(seconds: 2), (_) {
      _pollNativeDiagnostics();
    });
  }

  Future<void> _configureNativePlayer(mk.NativePlayer native) async {
    try {
      await native.setProperty('hwdec', _hwEnabled ? 'auto-safe' : 'no');
      await native.setProperty('cache', 'yes');
      await native.setProperty('demuxer-max-bytes', '67108864');
      await native.setProperty('demuxer-max-back-bytes', '16777216');
      await native.setProperty('hls-bitrate', 'max');
    } catch (_) {
      // Property configuration may be partially unsupported on non-native backends.
    }
  }

  void _publishTracks(mk.Tracks tracks) {
    final audioTracks = <AudioStreamTrack>[];
    var fallbackAudioIdx = 0;
    for (final t in tracks.audio) {
      if (t.id == 'auto' || t.id == 'no') continue;
      final parsedIdx = int.tryParse(t.id) ?? fallbackAudioIdx;
      fallbackAudioIdx++;
      audioTracks.add(
        AudioStreamTrack(
          streamIndex: parsedIdx,
          codec: t.codec ?? 'aac',
          channels: t.channelscount ?? t.audiochannels ?? 2,
          language: t.language ?? 'und',
          title: t.title,
          isDefault: t.isDefault ?? false,
          isPassthroughSupported: true,
        ),
      );
    }
    if (!_audioTracksController.isClosed) {
      _audioTracksController.add(audioTracks);
    }

    final subtitleTracks = <SubtitleTrack>[];
    var fallbackSubIdx = 0;
    for (final s in tracks.subtitle) {
      if (s.id == 'auto' || s.id == 'no') continue;
      final parsedIdx = int.tryParse(s.id) ?? fallbackSubIdx;
      fallbackSubIdx++;
      subtitleTracks.add(
        SubtitleTrack(
          streamIndex: parsedIdx,
          trackId: s.id,
          language: s.language ?? 'und',
          title: s.title,
          isDefault: s.isDefault ?? false,
        ),
      );
    }
    if (!_subtitleTracksController.isClosed) {
      _subtitleTracksController.add(subtitleTracks);
    }
  }

  Future<void> _pollNativeDiagnostics() async {
    final player = _player;
    if (player == null) return;
    final platform = player.platform;
    if (platform is! mk.NativePlayer) return;

    try {
      final hwdecCurrent = await platform.getProperty('hwdec-current');
      final videoCodec = await platform.getProperty('video-codec');
      final audioCodec = await platform.getProperty('audio-codec');
      final dropStr = await platform.getProperty('frame-drop-count');
      final fpsStr = await platform.getProperty('estimated-vf-fps');

      final activeHw = hwdecCurrent.isNotEmpty && hwdecCurrent != 'no';
      _emitTelemetry(
        PlaybackHardwareTelemetry(
          engineType: PlaybackEngineType.mediaKit,
          hardwareAccelerated: activeHw,
          hwdecMode: activeHw ? hwdecCurrent : 'no',
          videoDecoder: activeHw ? hwdecCurrent : 'software',
          videoCodec: videoCodec.isNotEmpty ? videoCodec : _telemetry.videoCodec,
          audioCodec: audioCodec.isNotEmpty ? audioCodec : _telemetry.audioCodec,
          width: player.state.width ?? _telemetry.width,
          height: player.state.height ?? _telemetry.height,
          fps: double.tryParse(fpsStr) ?? _telemetry.fps,
          droppedFrames: int.tryParse(dropStr) ?? _telemetry.droppedFrames,
          buffering: player.state.buffering,
        ),
      );
    } catch (_) {
      // Ignore transient query errors during stream open/teardown.
    }
  }

  @override
  Future<void> loadSource(
    String url, {
    PlaybackStrategy strategy = PlaybackStrategy.transcodeHls,
    int startPositionSeconds = 0,
  }) {
    return loadSourceWithHeaders(
      url,
      strategy: strategy,
      startPositionSeconds: startPositionSeconds,
    );
  }

  @override
  Future<void> loadSourceWithHeaders(
    String url, {
    Map<String, String> httpHeaders = const {},
    PlaybackStrategy strategy = PlaybackStrategy.transcodeHls,
    int startPositionSeconds = 0,
  }) async {
    await initialize();
    final player = _player;
    if (player == null) return;

    _lastError = null;
    _setStatus(PlaybackStatus.buffering);
    _position = Duration(seconds: startPositionSeconds);

    final media = mk.Media(
      url,
      httpHeaders: httpHeaders.isEmpty ? null : httpHeaders,
      start: startPositionSeconds > 0 ? Duration(seconds: startPositionSeconds) : null,
    );

    await player.open(media, play: false);
    if (_status != PlaybackStatus.error) {
      _setStatus(PlaybackStatus.ready);
    }
    await _pollNativeDiagnostics();
  }

  @override
  Future<void> play() async {
    final player = _player;
    if (player == null) return;
    await player.play();
    _setStatus(PlaybackStatus.playing);
  }

  @override
  Future<void> pause() async {
    final player = _player;
    if (player == null) return;
    await player.pause();
    _setStatus(PlaybackStatus.paused);
  }

  @override
  Future<void> seek(Duration position) async {
    final player = _player;
    if (player == null) return;
    _position = position;
    if (!_positionController.isClosed) {
      _positionController.add(position);
    }
    await player.seek(position);
  }

  @override
  Future<void> setPlaybackSpeed(double speed) async {
    final player = _player;
    if (player == null) return;
    await player.setRate(speed.clamp(0.25, 4.0));
  }

  @override
  Future<void> setVolume(double volume) async {
    final player = _player;
    if (player == null) return;
    // media_kit expects 0.0..100.0 while NativePlaybackBridge uses 0.0..1.0.
    await player.setVolume((volume.clamp(0.0, 1.0)) * 100.0);
  }

  @override
  Future<void> selectAudioTrack(String trackId) async {
    final player = _player;
    if (player == null) return;
    final matching = player.state.tracks.audio.cast<mk.AudioTrack?>().firstWhere(
          (t) => t?.id == trackId,
          orElse: () => null,
        );
    if (matching != null) {
      await player.setAudioTrack(matching);
    } else if (trackId == 'auto') {
      await player.setAudioTrack(mk.AudioTrack.auto());
    } else if (trackId == 'no') {
      await player.setAudioTrack(mk.AudioTrack.no());
    }
  }

  @override
  Future<void> selectSubtitleTrack(
    String trackId, {
    String? externalUri,
    String? title,
    String? language,
  }) async {
    final player = _player;
    if (player == null) return;
    if (trackId == 'no') {
      await player.setSubtitleTrack(mk.SubtitleTrack.no());
      return;
    }
    if (externalUri != null && externalUri.isNotEmpty) {
      await player.setSubtitleTrack(
        mk.SubtitleTrack.uri(
          externalUri,
          title: title,
          language: language,
        ),
      );
      return;
    }
    final matching = player.state.tracks.subtitle.cast<mk.SubtitleTrack?>().firstWhere(
          (t) => t?.id == trackId,
          orElse: () => null,
        );
    if (matching != null) {
      await player.setSubtitleTrack(matching);
    }
  }

  @override
  Future<void> setHardwareDecoding(bool enabled) async {
    _hwEnabled = enabled;
    final platform = _player?.platform;
    if (platform is mk.NativePlayer) {
      await platform.setProperty('hwdec', enabled ? 'auto-safe' : 'no');
    }
    await _pollNativeDiagnostics();
  }

  @override
  Future<void> dispose() async {
    _telemetryTimer?.cancel();
    _telemetryTimer = null;
    for (final sub in _subscriptions) {
      await sub.cancel();
    }
    _subscriptions.clear();
    await _player?.dispose();
    _player = null;
    _videoController = null;
    await _positionController.close();
    await _statusController.close();
    await _telemetryController.close();
    await _audioTracksController.close();
    await _subtitleTracksController.close();
  }
}
