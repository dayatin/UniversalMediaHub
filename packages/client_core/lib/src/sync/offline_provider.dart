import 'dart:async';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../providers/providers.dart';
import 'download_item.dart';
import 'download_manager.dart';
import 'sync_coordinator.dart';

class OfflineModeState {
  final bool isOffline;
  final bool autoDetected;
  final int storageCapBytes;
  final int usedBytes;
  final List<OfflineDownloadItem> downloads;
  final int pendingWatchCount;
  final bool isSyncing;
  final String? lastSyncSummary;

  const OfflineModeState({
    this.isOffline = false,
    this.autoDetected = false,
    this.storageCapBytes = OfflineDownloadManager.defaultStorageCapBytes,
    this.usedBytes = 0,
    this.downloads = const [],
    this.pendingWatchCount = 0,
    this.isSyncing = false,
    this.lastSyncSummary,
  });

  int get completedDownloadsCount =>
      downloads.where((d) => d.status == DownloadStatus.completed).length;

  OfflineModeState copyWith({
    bool? isOffline,
    bool? autoDetected,
    int? storageCapBytes,
    int? usedBytes,
    List<OfflineDownloadItem>? downloads,
    int? pendingWatchCount,
    bool? isSyncing,
    String? lastSyncSummary,
    bool clearSummary = false,
  }) {
    return OfflineModeState(
      isOffline: isOffline ?? this.isOffline,
      autoDetected: autoDetected ?? this.autoDetected,
      storageCapBytes: storageCapBytes ?? this.storageCapBytes,
      usedBytes: usedBytes ?? this.usedBytes,
      downloads: downloads ?? this.downloads,
      pendingWatchCount: pendingWatchCount ?? this.pendingWatchCount,
      isSyncing: isSyncing ?? this.isSyncing,
      lastSyncSummary: clearSummary ? null : (lastSyncSummary ?? this.lastSyncSummary),
    );
  }
}

class OfflineModeNotifier extends Notifier<OfflineModeState> {
  StreamSubscription<List<OfflineDownloadItem>>? _dlSub;
  bool _disposed = false;

  @override
  OfflineModeState build() {
    final manager = ref.read(offlineDownloadManagerProvider);
    _dlSub?.cancel();
    _dlSub = manager.downloadsStream.listen((items) {
      if (_disposed) return;
      state = state.copyWith(
        downloads: items,
        usedBytes: manager.usedStorageBytes,
        storageCapBytes: manager.maxStorageBytes,
      );
    });

    ref.onDispose(() {
      _disposed = true;
      _dlSub?.cancel();
    });

    return OfflineModeState(
      downloads: manager.items,
      usedBytes: manager.usedStorageBytes,
      storageCapBytes: manager.maxStorageBytes,
    );
  }

  Future<void> initialize() async {
    final manager = ref.read(offlineDownloadManagerProvider);
    await manager.initialize();
    final pending = await ref.read(cacheRepositoryProvider).getPendingWatchEntries();
    if (_disposed) return;
    state = state.copyWith(
      downloads: manager.items,
      usedBytes: manager.usedStorageBytes,
      storageCapBytes: manager.maxStorageBytes,
      pendingWatchCount: pending.length,
    );
  }

  Future<void> setOfflineMode(bool offline, {bool autoDetected = false}) async {
    final wasOffline = state.isOffline;
    state = state.copyWith(isOffline: offline, autoDetected: autoDetected);
    if (wasOffline && !offline) {
      await reconnectAndSync();
    }
  }

  Future<void> markAutoOffline() async {
    if (!state.isOffline) {
      state = state.copyWith(isOffline: true, autoDetected: true);
    }
  }

  Future<void> toggleOfflineMode() async {
    await setOfflineMode(!state.isOffline, autoDetected: false);
  }

  Future<void> enqueueDownload({
    required String mediaId,
    required String title,
    String mediaType = 'movie',
    String fileExtension = 'mp4',
    int totalBytes = 0,
    bool encryptOnDevice = true,
    String? customUrl,
  }) async {
    final api = ref.read(apiClientProvider);
    final manager = ref.read(offlineDownloadManagerProvider);
    final url = customUrl ?? api.getDirectStreamUrl(mediaId);
    await manager.enqueueDownload(
      mediaId: mediaId,
      title: title,
      downloadUrl: url,
      totalBytes: totalBytes,
      mediaType: mediaType,
      fileExtension: fileExtension,
      encryptOnDevice: encryptOnDevice,
      httpHeaders: api.playbackHttpHeaders(),
    );
  }

  Future<void> pauseDownload(String mediaId) async {
    await ref.read(offlineDownloadManagerProvider).pauseDownload(mediaId);
  }

  Future<void> resumeDownload(String mediaId) async {
    final api = ref.read(apiClientProvider);
    await ref.read(offlineDownloadManagerProvider).resumeDownload(
          mediaId,
          httpHeaders: api.playbackHttpHeaders(),
        );
  }

  Future<void> deleteDownload(String mediaId) async {
    await ref.read(offlineDownloadManagerProvider).removeDownload(mediaId);
  }

  void setStorageCapBytes(int bytes) {
    final manager = ref.read(offlineDownloadManagerProvider);
    manager.setStorageCapBytes(bytes);
    state = state.copyWith(storageCapBytes: manager.maxStorageBytes);
  }

  Future<void> recordOfflineWatchProgress(
    String mediaId,
    int positionSeconds,
    int durationSeconds,
  ) async {
    final cache = ref.read(cacheRepositoryProvider);
    await cache.recordWatchProgress(mediaId, positionSeconds, durationSeconds);
    final pending = await cache.getPendingWatchEntries();
    if (!_disposed) {
      state = state.copyWith(pendingWatchCount: pending.length);
    }
  }

  Future<SyncReconciliationReport> reconnectAndSync() async {
    state = state.copyWith(isSyncing: true, clearSummary: true);
    final api = ref.read(apiClientProvider);
    final cache = ref.read(cacheRepositoryProvider);
    final coordinator = OfflineSyncCoordinator(apiClient: api, cacheRepository: cache);
    final report = await coordinator.synchronizeWithConflicts();
    final remaining = await cache.getPendingWatchEntries();

    if (!_disposed) {
      final summary = report.totalPending == 0
          ? 'All watch history up to date'
          : 'Synced ${report.pushedCount} item(s), ${report.serverWonCount} resolved from Hub';
      state = state.copyWith(
        isOffline: report.failedCount > 0 ? state.isOffline : false,
        autoDetected: false,
        isSyncing: false,
        pendingWatchCount: remaining.length,
        lastSyncSummary: summary,
      );
    }
    return report;
  }
}
