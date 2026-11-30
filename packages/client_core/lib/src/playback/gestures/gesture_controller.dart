import 'dart:async';
import 'package:flutter/services.dart';

enum GestureActionType {
  none,
  scrub,
  volume,
  brightness,
  seekJump;
}

class GesturePlaybackState {
  final bool isScrubbing;
  final int scrubPositionSeconds;
  final double brightness;
  final double volume;
  final GestureActionType activeGesture;
  final int? seekJumpSeconds;

  const GesturePlaybackState({
    this.isScrubbing = false,
    this.scrubPositionSeconds = 0,
    this.brightness = 0.8,
    this.volume = 0.8,
    this.activeGesture = GestureActionType.none,
    this.seekJumpSeconds,
  });

  GesturePlaybackState copyWith({
    bool? isScrubbing,
    int? scrubPositionSeconds,
    double? brightness,
    double? volume,
    GestureActionType? activeGesture,
    int? seekJumpSeconds,
    bool clearSeekJump = false,
  }) {
    return GesturePlaybackState(
      isScrubbing: isScrubbing ?? this.isScrubbing,
      scrubPositionSeconds: scrubPositionSeconds ?? this.scrubPositionSeconds,
      brightness: brightness ?? this.brightness,
      volume: volume ?? this.volume,
      activeGesture: activeGesture ?? this.activeGesture,
      seekJumpSeconds: clearSeekJump ? null : (seekJumpSeconds ?? this.seekJumpSeconds),
    );
  }
}

class GesturePlaybackController {
  GesturePlaybackState _state = const GesturePlaybackState();
  final StreamController<GesturePlaybackState> _stateController =
      StreamController<GesturePlaybackState>.broadcast();

  final bool enableHaptics;

  GesturePlaybackController({this.enableHaptics = true});

  GesturePlaybackState get state => _state;
  Stream<GesturePlaybackState> get stateStream => _stateController.stream;

  void onHorizontalDragStart(int currentPositionSeconds) {
    _state = _state.copyWith(
      isScrubbing: true,
      scrubPositionSeconds: currentPositionSeconds,
      activeGesture: GestureActionType.scrub,
    );
    _emit();
  }

  void onHorizontalDragUpdate(double deltaPixels, int durationSeconds) {
    if (!_state.isScrubbing || durationSeconds <= 0) return;

    // 1 pixel = ~1 second at standard density, scaling with drag speed
    final deltaSeconds = (deltaPixels * 0.8).round();
    final newPosition = (_state.scrubPositionSeconds + deltaSeconds).clamp(0, durationSeconds);

    if (newPosition != _state.scrubPositionSeconds) {
      // Trigger haptic pulse on every 30-second boundary crossed
      if (enableHaptics && (newPosition ~/ 30) != (_state.scrubPositionSeconds ~/ 30)) {
        HapticFeedback.selectionClick();
      }

      _state = _state.copyWith(
        scrubPositionSeconds: newPosition,
        activeGesture: GestureActionType.scrub,
      );
      _emit();
    }
  }

  int onHorizontalDragEnd() {
    final finalPosition = _state.scrubPositionSeconds;
    _state = _state.copyWith(
      isScrubbing: false,
      activeGesture: GestureActionType.none,
    );
    _emit();
    return finalPosition;
  }

  void onVerticalDragBrightness(double deltaY) {
    // Upward drag deltaY is negative, increasing brightness
    final change = -deltaY * 0.005;
    final newBrightness = (_state.brightness + change).clamp(0.0, 1.0);
    _state = _state.copyWith(
      brightness: newBrightness,
      activeGesture: GestureActionType.brightness,
    );
    _emit();
  }

  void onVerticalDragVolume(double deltaY) {
    // Upward drag deltaY is negative, increasing volume
    final change = -deltaY * 0.005;
    final newVolume = (_state.volume + change).clamp(0.0, 1.0);
    _state = _state.copyWith(
      volume: newVolume,
      activeGesture: GestureActionType.volume,
    );
    _emit();
  }

  void onVerticalDragEnd() {
    _state = _state.copyWith(activeGesture: GestureActionType.none);
    _emit();
  }

  int onDoubleTapSeek(bool isRightSide, int currentPositionSeconds, int durationSeconds) {
    final jumpDelta = isRightSide ? 10 : -10;
    final targetPosition = (currentPositionSeconds + jumpDelta).clamp(0, durationSeconds);

    if (enableHaptics) {
      HapticFeedback.mediumImpact();
    }

    _state = _state.copyWith(
      seekJumpSeconds: jumpDelta,
      activeGesture: GestureActionType.seekJump,
    );
    _emit();

    Timer(const Duration(milliseconds: 600), () {
      _state = _state.copyWith(
        clearSeekJump: true,
        activeGesture: GestureActionType.none,
      );
      _emit();
    });

    return targetPosition;
  }

  void _emit() {
    _stateController.add(_state);
  }

  void dispose() {
    _stateController.close();
  }
}
