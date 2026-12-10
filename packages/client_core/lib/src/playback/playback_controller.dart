import 'dart:async';
import '../api/api_client.dart';
import '../models/streaming.dart';
import 'playback_engine.dart';
import 'webvtt_parser.dart';

class PlaybackController {
  final ApiClient apiClient;
  final NativePlaybackBridge bridge;

  StreamingSession? _session;
  PlaybackDecision? _decision;
  WebVttSubtitle? _activeSubtitle;
  List<WebVttCue> _activeCues = const [];
  int _lastReportedPositionSeconds = 0;
  Timer? _heartbeatTimer;
  StreamSubscription<Duration>? _positionSubscription;

  final StreamController<List<WebVttCue>> _cuesController = StreamController<List<WebVttCue>>.broadcast();

  PlaybackController({
    required this.apiClient,
    required this.bridge,
  });

  StreamingSession? get session => _session;
  PlaybackDecision? get decision => _decision;
  List<WebVttCue> get activeCues => _activeCues;
  Stream<List<WebVttCue>> get cuesStream => _cuesController.stream;

  Future<void> initialize() async {
    await bridge.initialize();
    _positionSubscription = bridge.positionStream.listen(_onPositionUpdated);
  }

  Future<bool> startPlayback({
    required String mediaId,
    String versionId = 'v1',
    int startPositionSeconds = 0,
    int durationSeconds = 0,
    int maxBitrateBps = 8000000,
    String clientCodec = 'h264,aac',
  }) async {
    try {
      _decision = await apiClient.evaluatePlaybackDecision(
        mediaId: mediaId,
        versionId: versionId,
        maxBitrateBps: maxBitrateBps,
        clientCodec: clientCodec,
      );

      _session = await apiClient.startStreamingSession(
        mediaId: mediaId,
        versionId: versionId,
        startPositionSeconds: startPositionSeconds,
        durationSeconds: durationSeconds > 0 ? durationSeconds : null,
        maxBitrateBps: maxBitrateBps,
      );

      final directPath = _session!.directStreamUrl ?? _decision!.directStreamUrl;
      final hlsPath = _session!.masterPlaylistUrl ?? _decision!.hlsMasterPlaylistUrl;
      String streamUrl;
      if (_decision!.strategy == PlaybackStrategy.directPlay && directPath != null) {
        streamUrl = apiClient.resolvePlaybackUri(directPath);
      } else if (hlsPath != null) {
        streamUrl = apiClient.resolvePlaybackUri(hlsPath);
      } else {
        streamUrl = apiClient.getHlsMasterPlaylistUrl(_session!.sessionId, includeTokenQuery: true);
      }

      await bridge.loadSourceWithHeaders(
        streamUrl,
        httpHeaders: apiClient.playbackHttpHeaders(),
        strategy: _decision!.strategy,
        startPositionSeconds: startPositionSeconds,
      );

      _lastReportedPositionSeconds = startPositionSeconds;
      await bridge.play();
      _startHeartbeatTimer();
      return true;
    } catch (_) {
      return false;
    }
  }

  void _onPositionUpdated(Duration position) {
    final posSec = position.inSeconds;
    if (_activeSubtitle != null) {
      final cues = _activeSubtitle!.getActiveCues(position.inMilliseconds);
      _activeCues = cues;
      _cuesController.add(cues);
    }

    _lastReportedPositionSeconds = posSec;
  }

  void _startHeartbeatTimer() {
    _heartbeatTimer?.cancel();
    _heartbeatTimer = Timer.periodic(const Duration(seconds: 10), (_) async {
      final s = _session;
      if (s != null && bridge.currentStatus == PlaybackStatus.playing) {
        try {
          await apiClient.sendHeartbeat(s.sessionId, _lastReportedPositionSeconds);
        } catch (_) {}
      }
    });
  }

  Future<void> pause() async {
    await bridge.pause();
    _reportCurrentProgress();
  }

  Future<void> play() async {
    await bridge.play();
  }

  Future<void> seek(Duration position) async {
    await bridge.seek(position);
  }

  void loadSubtitleContent(String vttContent) {
    _activeSubtitle = WebVttSubtitle.parse(vttContent);
  }

  void clearSubtitles() {
    _activeSubtitle = null;
    _activeCues = const [];
    _cuesController.add(_activeCues);
  }

  Future<void> _reportCurrentProgress() async {
    final s = _session;
    if (s != null) {
      try {
        await apiClient.reportWatchProgress(
          mediaId: s.mediaId,
          positionSeconds: _lastReportedPositionSeconds,
          durationSeconds: bridge.duration.inSeconds,
        );
      } catch (_) {}
    }
  }

  Future<void> stop() async {
    _heartbeatTimer?.cancel();
    _heartbeatTimer = null;
    await _reportCurrentProgress();

    final s = _session;
    if (s != null) {
      try {
        await apiClient.terminateStreamingSession(s.sessionId);
      } catch (_) {}
      _session = null;
    }

    _decision = null;
    clearSubtitles();
    await bridge.pause();
  }

  Future<void> dispose() async {
    await stop();
    await _positionSubscription?.cancel();
    await _cuesController.close();
    await bridge.dispose();
  }
}
