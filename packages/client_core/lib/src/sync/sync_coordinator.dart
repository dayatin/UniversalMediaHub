import '../api/api_client.dart';
import '../cache/cache_repository.dart';

enum WatchConflictResolution {
  pushedLocal,
  keptRemoteCompleted,
  keptRemoteAhead,
  deferredOffline,
}

class SyncConflictDecision {
  final String mediaId;
  final int localPositionSeconds;
  final int? remotePositionSeconds;
  final WatchConflictResolution resolution;

  const SyncConflictDecision({
    required this.mediaId,
    required this.localPositionSeconds,
    this.remotePositionSeconds,
    required this.resolution,
  });
}

class SyncReconciliationReport {
  final int totalPending;
  final int pushedCount;
  final int serverWonCount;
  final int failedCount;
  final List<SyncConflictDecision> decisions;

  const SyncReconciliationReport({
    required this.totalPending,
    required this.pushedCount,
    required this.serverWonCount,
    required this.failedCount,
    this.decisions = const [],
  });

  int get resolvedCount => pushedCount + serverWonCount;
}

class OfflineSyncCoordinator {
  final ApiClient apiClient;
  final OfflineCacheRepository cacheRepository;

  OfflineSyncCoordinator({
    required this.apiClient,
    required this.cacheRepository,
  });

  /// Drains pending watch history progress queued while offline per FR-CLI-003 and ADR-013,
  /// reconciling timestamp and completion conflicts with `umh-host`.
  Future<int> synchronizePendingWatchHistory() async {
    final report = await synchronizeWithConflicts();
    return report.resolvedCount;
  }

  Future<SyncReconciliationReport> synchronizeWithConflicts() async {
    final entries = await cacheRepository.getPendingWatchEntries();
    if (entries.isEmpty) {
      return const SyncReconciliationReport(
        totalPending: 0,
        pushedCount: 0,
        serverWonCount: 0,
        failedCount: 0,
      );
    }

    var pushed = 0;
    var serverWon = 0;
    var failed = 0;
    final decisions = <SyncConflictDecision>[];

    for (final entry in entries) {
      try {
        Map<String, dynamic>? remote;
        try {
          remote = await apiClient.getWatchProgress(entry.mediaId);
        } catch (_) {
          // If server does not implement progress GET or mock does not expose it, push directly.
          remote = null;
        }

        if (remote != null) {
          final decision = _reconcileConflict(entry, remote);
          if (decision.resolution == WatchConflictResolution.keptRemoteCompleted ||
              decision.resolution == WatchConflictResolution.keptRemoteAhead) {
            await cacheRepository.clearPendingWatchProgress(entry.mediaId);
            serverWon++;
            decisions.add(decision);
            continue;
          }
        }

        await apiClient.reportWatchProgress(
          mediaId: entry.mediaId,
          positionSeconds: entry.positionSeconds,
          durationSeconds: entry.durationSeconds,
        );
        await cacheRepository.clearPendingWatchProgress(entry.mediaId);
        pushed++;
        decisions.add(
          SyncConflictDecision(
            mediaId: entry.mediaId,
            localPositionSeconds: entry.positionSeconds,
            remotePositionSeconds: _parseRemotePosition(remote),
            resolution: WatchConflictResolution.pushedLocal,
          ),
        );
      } catch (_) {
        failed++;
        decisions.add(
          SyncConflictDecision(
            mediaId: entry.mediaId,
            localPositionSeconds: entry.positionSeconds,
            resolution: WatchConflictResolution.deferredOffline,
          ),
        );
      }
    }

    return SyncReconciliationReport(
      totalPending: entries.length,
      pushedCount: pushed,
      serverWonCount: serverWon,
      failedCount: failed,
      decisions: decisions,
    );
  }

  int? _parseRemotePosition(Map<String, dynamic>? remote) {
    if (remote == null) return null;
    final raw = remote['position_secs'] ?? remote['position_seconds'];
    return raw is num ? raw.round() : null;
  }

  SyncConflictDecision _reconcileConflict(
    PendingWatchProgressEntry local,
    Map<String, dynamic> remote,
  ) {
    final remotePos = _parseRemotePosition(remote) ?? 0;
    final remoteDurRaw = remote['duration_secs'] ?? remote['duration_seconds'];
    final remoteDur = remoteDurRaw is num ? remoteDurRaw.round() : local.durationSeconds;
    final remoteCompleted = remote['completed'] as bool? ??
        (remoteDur > 0 && remotePos >= (remoteDur * 0.92));

    var remoteUpdatedMs = 0;
    final rawTs = remote['updated_at'] ?? remote['last_watched_at'];
    if (rawTs is String) {
      remoteUpdatedMs = DateTime.tryParse(rawTs)?.millisecondsSinceEpoch ?? 0;
    } else if (rawTs is num) {
      remoteUpdatedMs = rawTs.toInt();
    }

    // Rule 1: If remote was completed strictly after or same time as local offline bookmark, preserve completion.
    if (remoteCompleted && remoteUpdatedMs >= local.updatedAtMs) {
      return SyncConflictDecision(
        mediaId: local.mediaId,
        localPositionSeconds: local.positionSeconds,
        remotePositionSeconds: remotePos,
        resolution: WatchConflictResolution.keptRemoteCompleted,
      );
    }

    // Rule 2: If remote timestamp is strictly newer AND remote position is further ahead than local, honor remote.
    if (remoteUpdatedMs > local.updatedAtMs && remotePos > local.positionSeconds) {
      return SyncConflictDecision(
        mediaId: local.mediaId,
        localPositionSeconds: local.positionSeconds,
        remotePositionSeconds: remotePos,
        resolution: WatchConflictResolution.keptRemoteAhead,
      );
    }

    return SyncConflictDecision(
      mediaId: local.mediaId,
      localPositionSeconds: local.positionSeconds,
      remotePositionSeconds: remotePos,
      resolution: WatchConflictResolution.pushedLocal,
    );
  }
}
