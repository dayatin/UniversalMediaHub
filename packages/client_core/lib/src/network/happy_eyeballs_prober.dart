import 'dart:async';
import 'package:http/http.dart' as http;
import 'connection_candidate.dart';

class HappyEyeballsProber {
  final http.Client _httpClient;
  Timer? _lanPromotionTimer;
  ConnectionCandidate? _activeCandidate;

  HappyEyeballsProber({http.Client? httpClient}) : _httpClient = httpClient ?? http.Client();

  ConnectionCandidate? get activeCandidate => _activeCandidate;

  Future<ConnectionCandidate> probeCandidate(
    ConnectionCandidate candidate, {
    Duration timeout = const Duration(milliseconds: 1500),
  }) async {
    final pingUri = candidate.uri.replace(path: '/api/v1/system/ping');
    final sw = Stopwatch()..start();
    try {
      final res = await _httpClient.get(pingUri).timeout(timeout);
      sw.stop();
      if (res.statusCode >= 200 && res.statusCode < 300) {
        return candidate.copyWith(
          isReachable: true,
          latencyMs: sw.elapsedMilliseconds,
        );
      }
      return candidate.copyWith(isReachable: false, latencyMs: -1);
    } catch (_) {
      sw.stop();
      return candidate.copyWith(isReachable: false, latencyMs: -1);
    }
  }

  /// 4-Tier Happy Eyeballs selection cascade.
  /// Launches candidate probes with staggered cascading delays.
  Future<ConnectionCandidate?> selectBestCandidate(
    List<ConnectionCandidate> candidates, {
    Duration staggerDelay = const Duration(milliseconds: 100),
  }) async {
    if (candidates.isEmpty) return null;

    final sortedCandidates = List<ConnectionCandidate>.from(candidates)
      ..sort((a, b) => a.tier.priority.compareTo(b.tier.priority));

    final completer = Completer<ConnectionCandidate?>();
    final reachableResults = <ConnectionCandidate>[];
    int completedCount = 0;

    for (int i = 0; i < sortedCandidates.length; i++) {
      final candidate = sortedCandidates[i];
      Future.delayed(staggerDelay * i, () async {
        if (completer.isCompleted) return;
        final result = await probeCandidate(candidate);
        completedCount++;

        if (result.isReachable) {
          reachableResults.add(result);
          // If Direct LAN succeeded, immediately complete without waiting for others
          if (result.tier == ConnectionTier.directLan && !completer.isCompleted) {
            completer.complete(result);
          }
        }

        if (completedCount == sortedCandidates.length && !completer.isCompleted) {
          if (reachableResults.isNotEmpty) {
            // Sort by priority first, then latency
            reachableResults.sort((a, b) {
              final prioComp = a.tier.priority.compareTo(b.tier.priority);
              if (prioComp != 0) return prioComp;
              return a.latencyMs.compareTo(b.latencyMs);
            });
            completer.complete(reachableResults.first);
          } else {
            completer.complete(null);
          }
        }
      });
    }

    // Safety timeout
    final chosen = await completer.future.timeout(
      const Duration(seconds: 4),
      onTimeout: () => reachableResults.isNotEmpty ? reachableResults.first : null,
    );

    _activeCandidate = chosen;
    return chosen;
  }

  /// Background LAN promotion watcher (60-second periodic probe per ADR-009)
  void startLanPromotionWatcher({
    required List<ConnectionCandidate> lanCandidates,
    required void Function(ConnectionCandidate promoted) onPromoted,
    Duration interval = const Duration(seconds: 60),
  }) {
    _lanPromotionTimer?.cancel();
    _lanPromotionTimer = Timer.periodic(interval, (_) async {
      // Only seek promotion if not currently on LAN
      if (_activeCandidate != null && _activeCandidate!.tier == ConnectionTier.directLan) {
        return;
      }

      for (final lanCandidate in lanCandidates) {
        final result = await probeCandidate(lanCandidate, timeout: const Duration(milliseconds: 800));
        if (result.isReachable) {
          _activeCandidate = result;
          onPromoted(result);
          break;
        }
      }
    });
  }

  void stopLanPromotionWatcher() {
    _lanPromotionTimer?.cancel();
    _lanPromotionTimer = null;
  }

  void dispose() {
    stopLanPromotionWatcher();
  }
}
