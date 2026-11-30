import '../api/api_client.dart';
import '../cache/cache_repository.dart';

class OfflineSyncCoordinator {
  final ApiClient apiClient;
  final OfflineCacheRepository cacheRepository;

  OfflineSyncCoordinator({
    required this.apiClient,
    required this.cacheRepository,
  });

  /// Drains pending watch history progress queued while offline per FR-CLI-003 and ADR-013.
  Future<int> synchronizePendingWatchHistory() async {
    final pending = await cacheRepository.getPendingWatchProgress();
    if (pending.isEmpty) return 0;

    int syncedCount = 0;
    for (final entry in pending.entries) {
      final mediaId = entry.key;
      final positionSeconds = entry.value;

      try {
        await apiClient.reportWatchProgress(
          mediaId: mediaId,
          positionSeconds: positionSeconds,
          durationSeconds: 0,
        );
        await cacheRepository.clearPendingWatchProgress(mediaId);
        syncedCount++;
      } catch (_) {
        // Will retry on next connectivity sync window
      }
    }

    return syncedCount;
  }
}
