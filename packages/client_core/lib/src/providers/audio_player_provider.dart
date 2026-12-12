import 'dart:async';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../models/media.dart';
import '../models/streaming.dart';
import '../playback/playback_engine.dart';
import 'providers.dart';

enum AudioRepeatMode {
  off,
  all,
  one,
}

class AudioPlayerState {
  final AudioTrack? currentTrack;
  final List<AudioTrack> queue;
  final int queueIndex;
  final bool isPlaying;
  final int positionSeconds;
  final int durationSeconds;
  final AudioRepeatMode repeatMode;
  final bool isShuffled;
  final double volume;
  final String? errorMessage;

  const AudioPlayerState({
    this.currentTrack,
    this.queue = const [],
    this.queueIndex = -1,
    this.isPlaying = false,
    this.positionSeconds = 0,
    this.durationSeconds = 0,
    this.repeatMode = AudioRepeatMode.off,
    this.isShuffled = false,
    this.volume = 0.9,
    this.errorMessage,
  });

  bool get isActive => currentTrack != null;

  bool get hasNext {
    if (queue.isEmpty) return false;
    if (repeatMode == AudioRepeatMode.all || repeatMode == AudioRepeatMode.one) return true;
    return queueIndex >= 0 && queueIndex + 1 < queue.length;
  }

  bool get hasPrevious {
    if (queue.isEmpty) return false;
    if (positionSeconds > 3 || repeatMode == AudioRepeatMode.all) return true;
    return queueIndex > 0;
  }

  double get progressFraction {
    final total = durationSeconds > 0 ? durationSeconds : (currentTrack?.durationSeconds ?? 0);
    if (total <= 0) return 0.0;
    return (positionSeconds / total).clamp(0.0, 1.0);
  }

  AudioPlayerState copyWith({
    AudioTrack? currentTrack,
    List<AudioTrack>? queue,
    int? queueIndex,
    bool? isPlaying,
    int? positionSeconds,
    int? durationSeconds,
    AudioRepeatMode? repeatMode,
    bool? isShuffled,
    double? volume,
    String? errorMessage,
    bool clearTrack = false,
    bool clearError = false,
  }) {
    return AudioPlayerState(
      currentTrack: clearTrack ? null : (currentTrack ?? this.currentTrack),
      queue: queue ?? this.queue,
      queueIndex: queueIndex ?? this.queueIndex,
      isPlaying: isPlaying ?? this.isPlaying,
      positionSeconds: positionSeconds ?? this.positionSeconds,
      durationSeconds: durationSeconds ?? this.durationSeconds,
      repeatMode: repeatMode ?? this.repeatMode,
      isShuffled: isShuffled ?? this.isShuffled,
      volume: volume ?? this.volume,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }
}

class AudioPlayerNotifier extends Notifier<AudioPlayerState> {
  ApiClient get _apiClient => ref.read(apiClientProvider);

  NativePlaybackBridge? _bridge;
  StreamSubscription<Duration>? _positionSub;
  StreamSubscription<PlaybackStatus>? _statusSub;
  bool _disposed = false;

  @override
  AudioPlayerState build() {
    _disposed = false;
    ref.onDispose(() {
      _disposed = true;
      _positionSub?.cancel();
      _statusSub?.cancel();
      _bridge?.dispose();
      _bridge = null;
    });
    return const AudioPlayerState();
  }

  Future<NativePlaybackBridge> _ensureBridge() async {
    if (_bridge != null) return _bridge!;
    final bridge = ref.read(playbackBridgeFactoryProvider)();
    _bridge = bridge;
    await bridge.initialize();
    _positionSub = bridge.positionStream.listen((pos) {
      if (!_disposed && state.isActive) {
        final durSecs = bridge.duration.inSeconds;
        state = state.copyWith(
          positionSeconds: pos.inSeconds,
          durationSeconds: durSecs > 0 ? durSecs : state.durationSeconds,
        );
      }
    });
    _statusSub = bridge.statusStream.listen((status) {
      if (!_disposed && state.isActive && status == PlaybackStatus.ended) {
        unawaited(next());
      }
    });
    return bridge;
  }

  Future<void> playTrack(AudioTrack track, {List<AudioTrack>? queue}) async {
    final nextQueue = queue != null && queue.isNotEmpty ? List<AudioTrack>.from(queue) : [track];
    var idx = nextQueue.indexWhere((t) => t.id == track.id);
    if (idx < 0) {
      nextQueue.insert(0, track);
      idx = 0;
    }

    state = state.copyWith(
      currentTrack: track,
      queue: nextQueue,
      queueIndex: idx,
      isPlaying: true,
      positionSeconds: 0,
      durationSeconds: track.durationSeconds,
      clearError: true,
    );

    final streamUrl = _apiClient.getAudioStreamUrl(track.id);
    final headers = _apiClient.playbackHttpHeaders();
    try {
      final bridge = await _ensureBridge();
      await bridge.loadSourceWithHeaders(
        streamUrl,
        strategy: PlaybackStrategy.directPlay,
        httpHeaders: headers,
      );
      await bridge.setVolume(state.volume);
      await bridge.play();
    } catch (e) {
      if (!_disposed) {
        state = state.copyWith(errorMessage: e.toString());
      }
    }
  }

  Future<void> togglePlayPause() async {
    if (!state.isActive) return;
    final nextPlaying = !state.isPlaying;
    state = state.copyWith(isPlaying: nextPlaying);
    try {
      if (nextPlaying) {
        await _bridge?.play();
      } else {
        await _bridge?.pause();
      }
    } catch (_) {}
  }

  Future<void> next() async {
    if (state.queue.isEmpty) return;
    int nextIndex;
    if (state.repeatMode == AudioRepeatMode.one) {
      nextIndex = state.queueIndex >= 0 ? state.queueIndex : 0;
    } else if (state.queueIndex + 1 < state.queue.length) {
      nextIndex = state.queueIndex + 1;
    } else if (state.repeatMode == AudioRepeatMode.all) {
      nextIndex = 0;
    } else {
      return;
    }
    await playTrack(state.queue[nextIndex], queue: state.queue);
  }

  Future<void> previous() async {
    if (state.queue.isEmpty) return;
    if (state.positionSeconds > 3) {
      await seek(0);
      return;
    }
    int prevIndex;
    if (state.queueIndex > 0) {
      prevIndex = state.queueIndex - 1;
    } else if (state.repeatMode == AudioRepeatMode.all) {
      prevIndex = state.queue.length - 1;
    } else {
      return;
    }
    await playTrack(state.queue[prevIndex], queue: state.queue);
  }

  Future<void> seek(int seconds) async {
    final total = state.durationSeconds > 0
        ? state.durationSeconds
        : (state.currentTrack?.durationSeconds ?? 0);
    final clamped = total > 0 ? seconds.clamp(0, total) : seconds.clamp(0, 1 << 30);
    state = state.copyWith(positionSeconds: clamped);
    try {
      await _bridge?.seek(Duration(seconds: clamped));
    } catch (_) {}
  }

  Future<void> setVolume(double volume) async {
    final clamped = volume.clamp(0.0, 1.0);
    state = state.copyWith(volume: clamped);
    try {
      await _bridge?.setVolume(clamped);
    } catch (_) {}
  }

  void cycleRepeatMode() {
    const order = [AudioRepeatMode.off, AudioRepeatMode.all, AudioRepeatMode.one];
    final nextMode = order[(order.indexOf(state.repeatMode) + 1) % order.length];
    state = state.copyWith(repeatMode: nextMode);
  }

  void toggleShuffle() {
    state = state.copyWith(isShuffled: !state.isShuffled);
  }

  Future<void> stop() async {
    try {
      await _bridge?.pause();
    } catch (_) {}
    state = const AudioPlayerState();
  }
}
