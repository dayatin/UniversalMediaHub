import 'dart:async';
import '../playback_engine.dart';

class RecoveryMetrics {
  final int totalStalls;
  final int totalDegradations;
  final int currentTierIndex;
  final DateTime? lastRecoveredAt;

  const RecoveryMetrics({
    this.totalStalls = 0,
    this.totalDegradations = 0,
    this.currentTierIndex = 0,
    this.lastRecoveredAt,
  });
}

class PlaybackRecoveryManager {
  final NativePlaybackBridge bridge;
  final Future<void> Function(int newTierIndex, int resumePositionSeconds) onDegradeQuality;

  Timer? _stallTimer;
  int _totalStalls = 0;
  int _totalDegradations = 0;
  int _currentTierIndex = 0;
  DateTime? _lastRecoveredAt;
  final Duration stallThreshold;

  PlaybackRecoveryManager({
    required this.bridge,
    required this.onDegradeQuality,
    int initialTierIndex = 0,
    this.stallThreshold = const Duration(milliseconds: 2500),
  }) : _currentTierIndex = initialTierIndex;

  RecoveryMetrics get metrics => RecoveryMetrics(
        totalStalls: _totalStalls,
        totalDegradations: _totalDegradations,
        currentTierIndex: _currentTierIndex,
        lastRecoveredAt: _lastRecoveredAt,
      );

  void onStatusChanged(PlaybackStatus status, int maxTiersCount) {
    if (status == PlaybackStatus.buffering) {
      _startStallTimer(maxTiersCount);
    } else {
      _stallTimer?.cancel();
      _stallTimer = null;
    }
  }

  void _startStallTimer(int maxTiersCount) {
    _stallTimer?.cancel();
    _stallTimer = Timer(stallThreshold, () async {
      await healStall(maxTiersCount);
    });
  }

  Future<bool> healStall(int maxTiersCount) async {
    _totalStalls++;
    final resumePosition = bridge.currentPosition.inSeconds;

    // Check if we can degrade to a lower quality tier
    if (_currentTierIndex + 1 < maxTiersCount) {
      _currentTierIndex++;
      _totalDegradations++;
      _lastRecoveredAt = DateTime.now();

      await onDegradeQuality(_currentTierIndex, resumePosition);
      return true;
    } else {
      // Re-trigger current stream without tier change
      await bridge.seek(Duration(seconds: resumePosition));
      await bridge.play();
      return false;
    }
  }

  void dispose() {
    _stallTimer?.cancel();
  }
}
