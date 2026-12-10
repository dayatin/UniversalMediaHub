import 'dart:async';
import 'dart:typed_data';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../providers/providers.dart';

class PhotoBackupState {
  final bool enabled;
  final bool wifiOnly;
  final String targetRootId;
  final int queuedCount;
  final int uploadedCount;
  final bool isSyncing;
  final DateTime? lastSyncAt;
  final String statusMessage;

  const PhotoBackupState({
    this.enabled = false,
    this.wifiOnly = true,
    this.targetRootId = 'camera-roll',
    this.queuedCount = 0,
    this.uploadedCount = 0,
    this.isSyncing = false,
    this.lastSyncAt,
    this.statusMessage = 'Disabled',
  });

  PhotoBackupState copyWith({
    bool? enabled,
    bool? wifiOnly,
    String? targetRootId,
    int? queuedCount,
    int? uploadedCount,
    bool? isSyncing,
    DateTime? lastSyncAt,
    String? statusMessage,
  }) {
    return PhotoBackupState(
      enabled: enabled ?? this.enabled,
      wifiOnly: wifiOnly ?? this.wifiOnly,
      targetRootId: targetRootId ?? this.targetRootId,
      queuedCount: queuedCount ?? this.queuedCount,
      uploadedCount: uploadedCount ?? this.uploadedCount,
      isSyncing: isSyncing ?? this.isSyncing,
      lastSyncAt: lastSyncAt ?? this.lastSyncAt,
      statusMessage: statusMessage ?? this.statusMessage,
    );
  }
}

class PhotoBackupNotifier extends Notifier<PhotoBackupState> {
  @override
  PhotoBackupState build() => const PhotoBackupState();

  void setEnabled(bool enabled) {
    state = state.copyWith(
      enabled: enabled,
      statusMessage: enabled
          ? (state.wifiOnly ? 'Auto-backup active (Wi-Fi only)' : 'Auto-backup active (Any network)')
          : 'Disabled',
    );
  }

  void setWifiOnly(bool wifiOnly) {
    state = state.copyWith(
      wifiOnly: wifiOnly,
      statusMessage: state.enabled
          ? (wifiOnly ? 'Auto-backup active (Wi-Fi only)' : 'Auto-backup active (Any network)')
          : 'Disabled',
    );
  }

  void enqueuePhotos(int count) {
    if (count <= 0) return;
    state = state.copyWith(
      queuedCount: state.queuedCount + count,
      statusMessage: '${state.queuedCount + count} photo(s) queued for backup',
    );
  }

  Future<bool> runBackupNow({List<({String name, Uint8List bytes})> items = const []}) async {
    if (!state.enabled) {
      state = state.copyWith(statusMessage: 'Enable Photo Auto-Backup first');
      return false;
    }

    state = state.copyWith(isSyncing: true, statusMessage: 'Backing up camera roll...');
    final api = ref.read(apiClientProvider);
    var completed = 0;

    for (final item in items) {
      try {
        final upload = await api.initUploadSession(
          rootId: state.targetRootId,
          path: '/MobileBackup/${item.name}',
          totalSizeBytes: item.bytes.length,
        );
        await api.uploadChunk(
          uploadId: upload.uploadId,
          chunkIndex: 0,
          offset: 0,
          bytes: item.bytes,
        );
        await api.commitUploadSession(upload.uploadId);
        completed++;
      } catch (_) {
        // Leave remaining queued items for retry when Hub connectivity returns.
      }
    }

    final remaining = (state.queuedCount - completed).clamp(0, 100000);
    state = state.copyWith(
      isSyncing: false,
      queuedCount: remaining,
      uploadedCount: state.uploadedCount + completed,
      lastSyncAt: DateTime.now(),
      statusMessage: remaining == 0
          ? 'Camera roll backed up'
          : '$remaining item(s) waiting for next sync',
    );
    return true;
  }
}
