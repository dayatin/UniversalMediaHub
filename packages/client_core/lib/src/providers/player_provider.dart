import 'dart:async';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../models/streaming.dart';
import 'providers.dart';

class PlayerState {
  final StreamingSession? session;
  final PlaybackDecision? decision;
  final int currentPositionSeconds;
  final int durationSeconds;
  final bool isPlaying;
  final int selectedQualityTierIndex;
  final SubtitleTrack? selectedSubtitle;
  final bool isLoading;
  final String? errorMessage;

  const PlayerState({
    this.session,
    this.decision,
    this.currentPositionSeconds = 0,
    this.durationSeconds = 0,
    this.isPlaying = false,
    this.selectedQualityTierIndex = 0,
    this.selectedSubtitle,
    this.isLoading = false,
    this.errorMessage,
  });

  PlayerState copyWith({
    StreamingSession? session,
    PlaybackDecision? decision,
    int? currentPositionSeconds,
    int? durationSeconds,
    bool? isPlaying,
    int? selectedQualityTierIndex,
    SubtitleTrack? selectedSubtitle,
    bool? isLoading,
    String? errorMessage,
    bool clearSubtitle = false,
    bool clearError = false,
  }) {
    return PlayerState(
      session: session ?? this.session,
      decision: decision ?? this.decision,
      currentPositionSeconds: currentPositionSeconds ?? this.currentPositionSeconds,
      durationSeconds: durationSeconds ?? this.durationSeconds,
      isPlaying: isPlaying ?? this.isPlaying,
      selectedQualityTierIndex: selectedQualityTierIndex ?? this.selectedQualityTierIndex,
      selectedSubtitle: clearSubtitle ? null : (selectedSubtitle ?? this.selectedSubtitle),
      isLoading: isLoading ?? this.isLoading,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }
}

class PlayerNotifier extends Notifier<PlayerState> {
  ApiClient get apiClient => ref.read(apiClientProvider);
  Timer? _heartbeatTimer;

  @override
  PlayerState build() {
    ref.onDispose(() {
      _heartbeatTimer?.cancel();
    });
    return const PlayerState();
  }

  Future<bool> startPlayback({
    required String mediaId,
    int startPositionSeconds = 0,
    int durationSeconds = 0,
  }) async {
    state = state.copyWith(
      isLoading: true,
      currentPositionSeconds: startPositionSeconds,
      durationSeconds: durationSeconds,
      clearError: true,
    );

    try {
      final decision = await apiClient.evaluatePlaybackDecision(
        mediaId: mediaId,
        maxBitrateBps: 8000000,
        clientCodec: 'h264,aac',
      );

      final session = await apiClient.startStreamingSession(
        mediaId: mediaId,
        startPositionSeconds: startPositionSeconds,
      );

      state = state.copyWith(
        session: session,
        decision: decision,
        isPlaying: true,
        isLoading: false,
      );

      _startHeartbeatTimer();
      return true;
    } catch (e) {
      state = state.copyWith(
        isLoading: false,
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
      if (s != null && state.isPlaying) {
        try {
          await apiClient.sendHeartbeat(s.sessionId, state.currentPositionSeconds);
        } catch (_) {}
      }
    });
  }

  void updatePosition(int seconds) {
    state = state.copyWith(currentPositionSeconds: seconds);
  }

  void setPlaying(bool playing) {
    state = state.copyWith(isPlaying: playing);
  }

  void selectQualityTier(int tierIndex) {
    state = state.copyWith(selectedQualityTierIndex: tierIndex);
  }

  void selectSubtitle(SubtitleTrack? track) {
    if (track == null) {
      state = state.copyWith(clearSubtitle: true);
    } else {
      state = state.copyWith(selectedSubtitle: track);
    }
  }

  Future<void> stopPlayback() async {
    _heartbeatTimer?.cancel();
    _heartbeatTimer = null;

    final s = state.session;
    if (s != null) {
      try {
        await apiClient.terminateStreamingSession(s.sessionId);
      } catch (_) {}
    }

    state = const PlayerState();
  }
}
