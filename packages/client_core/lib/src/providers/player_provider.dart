import 'dart:async';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../models/streaming.dart';
import '../playback/audio/audio_track_manager.dart';
import '../playback/playback_engine.dart';
import 'providers.dart';

class PlayerState {
  final StreamingSession? session;
  final PlaybackDecision? decision;
  final int currentPositionSeconds;
  final int durationSeconds;
  final bool isPlaying;
  final bool isBuffering;
  final double playbackSpeed;
  final double volume;
  final bool hardwareDecodingEnabled;
  final int selectedQualityTierIndex;
  final List<AudioStreamTrack> audioTracks;
  final AudioStreamTrack? selectedAudioTrack;
  final List<SubtitleTrack> subtitleTracks;
  final SubtitleTrack? selectedSubtitle;
  final PlaybackHardwareTelemetry? telemetry;
  final Object? videoController;
  final String? streamUrl;
  final bool isOfflinePlayback;
  final bool isLoading;
  final String? errorMessage;

  const PlayerState({
    this.session,
    this.decision,
    this.currentPositionSeconds = 0,
    this.durationSeconds = 0,
    this.isPlaying = false,
    this.isBuffering = false,
    this.playbackSpeed = 1.0,
    this.volume = 1.0,
    this.hardwareDecodingEnabled = true,
    this.selectedQualityTierIndex = 0,
    this.audioTracks = const [],
    this.selectedAudioTrack,
    this.subtitleTracks = const [],
    this.selectedSubtitle,
    this.telemetry,
    this.videoController,
    this.streamUrl,
    this.isOfflinePlayback = false,
    this.isLoading = false,
    this.errorMessage,
  });

  PlayerState copyWith({
    StreamingSession? session,
    PlaybackDecision? decision,
    int? currentPositionSeconds,
    int? durationSeconds,
    bool? isPlaying,
    bool? isBuffering,
    double? playbackSpeed,
    double? volume,
    bool? hardwareDecodingEnabled,
    int? selectedQualityTierIndex,
    List<AudioStreamTrack>? audioTracks,
    AudioStreamTrack? selectedAudioTrack,
    List<SubtitleTrack>? subtitleTracks,
    SubtitleTrack? selectedSubtitle,
    PlaybackHardwareTelemetry? telemetry,
    Object? videoController,
    String? streamUrl,
    bool? isOfflinePlayback,
    bool? isLoading,
    String? errorMessage,
    bool clearSession = false,
    bool clearDecision = false,
    bool clearAudioTrack = false,
    bool clearSubtitle = false,
    bool clearVideoController = false,
    bool clearStreamUrl = false,
    bool clearError = false,
  }) {
    return PlayerState(
      session: clearSession ? null : (session ?? this.session),
      decision: clearDecision ? null : (decision ?? this.decision),
      currentPositionSeconds: currentPositionSeconds ?? this.currentPositionSeconds,
      durationSeconds: durationSeconds ?? this.durationSeconds,
      isPlaying: isPlaying ?? this.isPlaying,
      isBuffering: isBuffering ?? this.isBuffering,
      playbackSpeed: playbackSpeed ?? this.playbackSpeed,
      volume: volume ?? this.volume,
      hardwareDecodingEnabled: hardwareDecodingEnabled ?? this.hardwareDecodingEnabled,
      selectedQualityTierIndex: selectedQualityTierIndex ?? this.selectedQualityTierIndex,
      audioTracks: audioTracks ?? this.audioTracks,
      selectedAudioTrack: clearAudioTrack ? null : (selectedAudioTrack ?? this.selectedAudioTrack),
      subtitleTracks: subtitleTracks ?? this.subtitleTracks,
      selectedSubtitle: clearSubtitle ? null : (selectedSubtitle ?? this.selectedSubtitle),
      telemetry: telemetry ?? this.telemetry,
      videoController: clearVideoController ? null : (videoController ?? this.videoController),
      streamUrl: clearStreamUrl ? null : (streamUrl ?? this.streamUrl),
      isOfflinePlayback: isOfflinePlayback ?? this.isOfflinePlayback,
      isLoading: isLoading ?? this.isLoading,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }
}

class PlayerNotifier extends Notifier<PlayerState> {
  ApiClient get apiClient => ref.read(apiClientProvider);

  NativePlaybackBridge? _bridge;
  Timer? _heartbeatTimer;
  final List<StreamSubscription<dynamic>> _bridgeSubs = [];
  bool _disposed = false;

  @override
  PlayerState build() {
    ref.onDispose(() {
      _disposed = true;
      _heartbeatTimer?.cancel();
      _heartbeatTimer = null;
      for (final sub in _bridgeSubs) {
        sub.cancel();
      }
      _bridgeSubs.clear();
      unawaited(_bridge?.dispose());
      _bridge = null;
    });
    return const PlayerState();
  }

  Future<NativePlaybackBridge> _ensureBridge() async {
    if (_bridge != null) return _bridge!;
    final factory = ref.read(playbackBridgeFactoryProvider);
    final bridge = factory();
    await bridge.initialize();
    _bridge = bridge;

    _bridgeSubs.add(
      bridge.positionStream.listen((pos) {
        if (_disposed) return;
        final durSec = bridge.duration.inSeconds;
        state = state.copyWith(
          currentPositionSeconds: pos.inSeconds,
          durationSeconds: durSec > 0 ? durSec : state.durationSeconds,
        );
      }),
    );

    _bridgeSubs.add(
      bridge.statusStream.listen((status) {
        if (_disposed) return;
        state = state.copyWith(
          isPlaying: status == PlaybackStatus.playing,
          isBuffering: status == PlaybackStatus.buffering,
          isLoading: status == PlaybackStatus.buffering && state.session == null,
        );
      }),
    );

    _bridgeSubs.add(
      bridge.telemetryStream.listen((telemetry) {
        if (_disposed) return;
        state = state.copyWith(telemetry: telemetry);
      }),
    );

    _bridgeSubs.add(
      bridge.audioTracksStream.listen((tracks) {
        if (_disposed || tracks.isEmpty) return;
        state = state.copyWith(
          audioTracks: tracks,
          selectedAudioTrack: state.selectedAudioTrack ??
              tracks.cast<AudioStreamTrack?>().firstWhere(
                    (t) => t?.isDefault == true,
                    orElse: () => tracks.first,
                  ),
        );
      }),
    );

    _bridgeSubs.add(
      bridge.subtitleTracksStream.listen((tracks) {
        if (_disposed || tracks.isEmpty) return;
        state = state.copyWith(subtitleTracks: tracks);
      }),
    );

    return bridge;
  }

  Future<bool> _tryStartOfflinePlayback({
    required String mediaId,
    required int startPositionSeconds,
    required int durationSeconds,
  }) async {
    final downloads = ref.read(offlineDownloadManagerProvider);
    if (!downloads.hasCompletedDownload(mediaId)) {
      return false;
    }

    final localUri = await downloads.materializePlayableFilePath(mediaId);
    if (localUri == null) {
      return false;
    }

    const decision = PlaybackDecision(
      strategy: PlaybackStrategy.directPlay,
      transcodeReason: 'Offline Encrypted Cache',
    );
    final session = StreamingSession(
      sessionId: 'offline-$mediaId',
      mediaId: mediaId,
      profileId: 'offline-local',
      strategy: PlaybackStrategy.directPlay,
      selectedTierIndex: 0,
      startPositionSeconds: startPositionSeconds,
      durationSeconds: durationSeconds,
      directStreamUrl: localUri,
      startedAt: DateTime.now(),
      lastHeartbeatAt: DateTime.now(),
    );

    NativePlaybackBridge? activeBridge;
    Object? videoController;
    PlaybackHardwareTelemetry? telemetry;
    String? engineWarning;

    try {
      activeBridge = await _ensureBridge();
      await activeBridge.loadSourceWithHeaders(
        localUri,
        strategy: PlaybackStrategy.directPlay,
        startPositionSeconds: startPositionSeconds,
      );
      await activeBridge.play();
      videoController = activeBridge.nativeVideoController;
      telemetry = activeBridge.currentTelemetry;
    } catch (e) {
      engineWarning = e.toString();
    }

    if (_disposed) return false;

    state = state.copyWith(
      session: session,
      decision: decision,
      durationSeconds: durationSeconds,
      isPlaying: true,
      isBuffering: false,
      isLoading: false,
      isOfflinePlayback: true,
      streamUrl: localUri,
      videoController: videoController,
      telemetry: telemetry,
      errorMessage: engineWarning,
    );

    _startHeartbeatTimer();
    return true;
  }

  Future<bool> startPlayback({
    required String mediaId,
    String versionId = 'v1',
    int startPositionSeconds = 0,
    int durationSeconds = 0,
    String clientPlatform = 'DesktopMpv',
    int maxBitrateBps = 8000000,
    String clientCodec = 'hevc,h264,aac',
  }) async {
    state = state.copyWith(
      isLoading: true,
      isBuffering: true,
      isOfflinePlayback: false,
      currentPositionSeconds: startPositionSeconds,
      durationSeconds: durationSeconds,
      clearError: true,
    );

    if (ref.read(offlineModeProvider).isOffline) {
      final offlineStarted = await _tryStartOfflinePlayback(
        mediaId: mediaId,
        startPositionSeconds: startPositionSeconds,
        durationSeconds: durationSeconds,
      );
      if (offlineStarted) return true;
      if (_disposed) return false;
      state = state.copyWith(
        isLoading: false,
        isBuffering: false,
        isPlaying: false,
        errorMessage: 'Offline mode active and media item is not downloaded locally.',
      );
      return false;
    }

    try {
      final decision = await apiClient.evaluatePlaybackDecision(
        mediaId: mediaId,
        versionId: versionId,
        maxBitrateBps: maxBitrateBps,
        clientCodec: clientCodec,
        clientPlatform: clientPlatform,
      );

      final session = await apiClient.startStreamingSession(
        mediaId: mediaId,
        versionId: versionId,
        startPositionSeconds: startPositionSeconds,
        durationSeconds: durationSeconds > 0 ? durationSeconds : null,
        maxBitrateBps: maxBitrateBps,
        clientPlatform: clientPlatform,
        replaceSessionId: state.session?.sessionId,
      );

      final directPath = session.directStreamUrl ?? decision.directStreamUrl;
      final hlsPath = session.masterPlaylistUrl ?? decision.hlsMasterPlaylistUrl;
      final effectiveStrategy = session.strategy;

      String resolvedStreamUrl;
      if (effectiveStrategy == PlaybackStrategy.directPlay && directPath != null) {
        resolvedStreamUrl = apiClient.resolvePlaybackUri(directPath);
      } else if (hlsPath != null) {
        resolvedStreamUrl = apiClient.resolvePlaybackUri(hlsPath);
      } else {
        resolvedStreamUrl = apiClient.getHlsMasterPlaylistUrl(
          session.sessionId,
          includeTokenQuery: true,
        );
      }

      final mergedSubtitles = <SubtitleTrack>[
        ...decision.subtitles,
        ...session.subtitleStreams,
      ];
      final effectiveDuration =
          session.durationSeconds > 0 ? session.durationSeconds : durationSeconds;

      NativePlaybackBridge? activeBridge;
      Object? videoController;
      PlaybackHardwareTelemetry? telemetry;
      String? engineWarning;

      try {
        activeBridge = await _ensureBridge();
        await activeBridge.loadSourceWithHeaders(
          resolvedStreamUrl,
          httpHeaders: apiClient.playbackHttpHeaders(),
          strategy: effectiveStrategy,
          startPositionSeconds: startPositionSeconds,
        );
        await activeBridge.play();
        videoController = activeBridge.nativeVideoController;
        telemetry = activeBridge.currentTelemetry;
      } catch (e) {
        // Headless test environments or devices missing MediaKit initialization still preserve
        // session telemetry cleanly while exposing diagnostics without crashing UI widgets.
        engineWarning = e.toString();
      }

      if (_disposed) return false;

      state = state.copyWith(
        session: session,
        decision: decision,
        durationSeconds: effectiveDuration,
        isPlaying: true,
        isBuffering: false,
        isLoading: false,
        isOfflinePlayback: false,
        streamUrl: resolvedStreamUrl,
        videoController: videoController,
        telemetry: telemetry,
        audioTracks: session.audioStreams,
        subtitleTracks: mergedSubtitles,
        errorMessage: engineWarning,
      );

      _startHeartbeatTimer();
      return true;
    } catch (e) {
      // Automatic airplane/unreachable Hub fallback when encrypted offline container exists.
      final offlineStarted = await _tryStartOfflinePlayback(
        mediaId: mediaId,
        startPositionSeconds: startPositionSeconds,
        durationSeconds: durationSeconds,
      );
      if (offlineStarted) {
        await ref.read(offlineModeProvider.notifier).markAutoOffline();
        return true;
      }
      if (_disposed) return false;
      state = state.copyWith(
        isLoading: false,
        isBuffering: false,
        isPlaying: false,
        errorMessage: e.toString(),
      );
      return false;
    }
  }

  void _startHeartbeatTimer() {
    _heartbeatTimer?.cancel();
    _heartbeatTimer = Timer.periodic(const Duration(seconds: 10), (_) async {
      final s = state.session;
      if (s == null) return;
      if (state.isOfflinePlayback) {
        await ref.read(offlineModeProvider.notifier).recordOfflineWatchProgress(
              s.mediaId,
              state.currentPositionSeconds,
              state.durationSeconds,
            );
        return;
      }
      try {
        await apiClient.sendHeartbeat(
          s.sessionId,
          state.currentPositionSeconds,
          isPaused: !state.isPlaying,
        );
        if (_disposed || !ref.mounted) return;
        await apiClient.reportWatchProgress(
          mediaId: s.mediaId,
          positionSeconds: state.currentPositionSeconds,
          durationSeconds: state.durationSeconds,
        );
      } catch (_) {
        if (_disposed || !ref.mounted) return;
        await ref.read(offlineModeProvider.notifier).recordOfflineWatchProgress(
              s.mediaId,
              state.currentPositionSeconds,
              state.durationSeconds,
            );
      }
    });
  }

  Future<void> seekTo(int seconds) async {
    if (_disposed || !ref.mounted) return;
    final maxSec = state.durationSeconds > 0 ? state.durationSeconds : seconds;
    final clamped = seconds.clamp(0, maxSec);
    state = state.copyWith(currentPositionSeconds: clamped);
    if (_bridge != null) {
      await _bridge!.seek(Duration(seconds: clamped));
    }
    if (_disposed || !ref.mounted) return;
    final s = state.session;
    if (s != null && state.isOfflinePlayback) {
      await ref.read(offlineModeProvider.notifier).recordOfflineWatchProgress(
            s.mediaId,
            clamped,
            state.durationSeconds,
          );
    }
  }

  Future<void> seekRelative(int deltaSeconds) async {
    await seekTo(state.currentPositionSeconds + deltaSeconds);
  }

  void updatePosition(int seconds) {
    unawaited(seekTo(seconds));
  }

  Future<void> setPlaying(bool playing) async {
    state = state.copyWith(isPlaying: playing);
    if (playing) {
      await _bridge?.play();
    } else {
      await _bridge?.pause();
    }
  }

  Future<void> togglePlayPause() async {
    await setPlaying(!state.isPlaying);
  }

  Future<void> setPlaybackSpeed(double speed) async {
    final clamped = speed.clamp(0.25, 4.0);
    state = state.copyWith(playbackSpeed: clamped);
    await _bridge?.setPlaybackSpeed(clamped);
  }

  Future<void> setVolume(double volume) async {
    final clamped = volume.clamp(0.0, 1.0);
    state = state.copyWith(volume: clamped);
    await _bridge?.setVolume(clamped);
  }

  Future<void> selectAudioTrack(AudioStreamTrack track) async {
    state = state.copyWith(selectedAudioTrack: track);
    await _bridge?.selectAudioTrack(track.streamIndex.toString());
  }

  Future<void> selectQualityTier(int tierIndex) async {
    state = state.copyWith(selectedQualityTierIndex: tierIndex);
    final session = state.session;
    final bridge = _bridge;
    if (session != null &&
        bridge != null &&
        state.decision?.strategy != PlaybackStrategy.directPlay) {
      final variantUrl = apiClient.getHlsVariantPlaylistUrl(
        session.sessionId,
        tierIndex,
        includeTokenQuery: true,
      );
      try {
        await bridge.loadSourceWithHeaders(
          variantUrl,
          httpHeaders: apiClient.playbackHttpHeaders(),
          strategy: state.decision?.strategy ?? PlaybackStrategy.transcodeHls,
          startPositionSeconds: state.currentPositionSeconds,
        );
        if (state.isPlaying) {
          await bridge.play();
        }
        state = state.copyWith(streamUrl: variantUrl);
      } catch (_) {}
    }
  }

  Future<void> selectSubtitle(SubtitleTrack? track) async {
    if (track == null) {
      state = state.copyWith(clearSubtitle: true);
      await _bridge?.selectSubtitleTrack('no');
      return;
    }

    state = state.copyWith(selectedSubtitle: track);
    final mediaId = state.session?.mediaId;
    String? externalUri;
    if (track.deliveryUrl != null && track.deliveryUrl!.isNotEmpty) {
      externalUri = apiClient.resolvePlaybackUri(track.deliveryUrl!);
    } else if (mediaId != null && track.trackId == null) {
      externalUri = apiClient.getSubtitleDeliveryUrl(mediaId, track.streamIndex);
    }

    await _bridge?.selectSubtitleTrack(
      track.trackId ?? track.streamIndex.toString(),
      externalUri: externalUri,
      title: track.title,
      language: track.language,
    );
  }

  Future<void> toggleHardwareDecoding() async {
    final next = !state.hardwareDecodingEnabled;
    state = state.copyWith(hardwareDecodingEnabled: next);
    await _bridge?.setHardwareDecoding(next);
    if (_bridge != null) {
      state = state.copyWith(telemetry: _bridge!.currentTelemetry);
    }
  }

  Future<void> stopPlayback() async {
    _heartbeatTimer?.cancel();
    _heartbeatTimer = null;

    final s = state.session;
    final pos = state.currentPositionSeconds;
    final dur = state.durationSeconds;
    final wasOffline = state.isOfflinePlayback;

    try {
      await _bridge?.pause();
    } catch (_) {}

    if (s != null) {
      if (wasOffline) {
        await ref.read(offlineModeProvider.notifier).recordOfflineWatchProgress(
              s.mediaId,
              pos,
              dur,
            );
      } else {
        try {
          await apiClient.reportWatchProgress(
            mediaId: s.mediaId,
            positionSeconds: pos,
            durationSeconds: dur,
          );
        } catch (_) {
          await ref.read(offlineModeProvider.notifier).recordOfflineWatchProgress(
                s.mediaId,
                pos,
                dur,
              );
        }
        try {
          await apiClient.terminateStreamingSession(s.sessionId);
        } catch (_) {}
      }
    }

    if (!_disposed) {
      state = const PlayerState();
    }
  }
}
