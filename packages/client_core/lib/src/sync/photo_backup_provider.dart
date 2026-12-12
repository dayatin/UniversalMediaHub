import 'dart:async';
import 'dart:math';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../providers/providers.dart';
import 'blake3.dart';

/// Platform scheduler abstraction backed by Android WorkManager and iOS BGTaskScheduler.
abstract class BackgroundBackupScheduler {
  Future<bool> schedulePeriodicBackup({
    required bool wifiOnly,
    required String targetRootId,
    int intervalMinutes = 360,
  });

  Future<bool> scheduleImmediateBackup({
    required bool wifiOnly,
    required String targetRootId,
  });

  Future<bool> cancelPeriodicBackup();
}

/// MethodChannel implementation targeting:
/// - Android `WorkManager` (`CameraBackupWorker`)
/// - iOS `BGTaskScheduler` (`com.umh.mobile.cameraBackup`)
class MethodChannelBackgroundBackupScheduler implements BackgroundBackupScheduler {
  static const MethodChannel _channel = MethodChannel('com.umh.mobile/background_backup');

  Future<bool> _invokeBool(String method, [Map<String, dynamic>? args]) async {
    try {
      final result = await _channel.invokeMethod<dynamic>(method, args);
      if (result is bool) return result;
      return true;
    } on MissingPluginException {
      // Headless tests or desktop platforms without mobile background work plugins.
      return false;
    } on PlatformException {
      return false;
    }
  }

  @override
  Future<bool> schedulePeriodicBackup({
    required bool wifiOnly,
    required String targetRootId,
    int intervalMinutes = 360,
  }) {
    return _invokeBool('schedulePeriodicBackup', {
      'wifiOnly': wifiOnly,
      'targetRootId': targetRootId,
      'intervalMinutes': intervalMinutes,
    });
  }

  @override
  Future<bool> scheduleImmediateBackup({
    required bool wifiOnly,
    required String targetRootId,
  }) {
    return _invokeBool('scheduleImmediateBackup', {
      'wifiOnly': wifiOnly,
      'targetRootId': targetRootId,
    });
  }

  @override
  Future<bool> cancelPeriodicBackup() => _invokeBool('cancelPeriodicBackup');
}

class CameraRollBackupItem {
  final String name;
  final Uint8List bytes;
  final String? relativeSubdir;

  const CameraRollBackupItem({
    required this.name,
    required this.bytes,
    this.relativeSubdir,
  });
}

class PhotoBackupState {
  final bool enabled;
  final bool wifiOnly;
  final String targetRootId;
  final int queuedCount;
  final int uploadedCount;
  final int deduplicatedCount;
  final bool isSyncing;
  final bool backgroundTaskScheduled;
  final DateTime? lastSyncAt;
  final String statusMessage;
  final Set<String> knownBlake3Hashes;

  const PhotoBackupState({
    this.enabled = false,
    this.wifiOnly = true,
    this.targetRootId = 'camera-roll',
    this.queuedCount = 0,
    this.uploadedCount = 0,
    this.deduplicatedCount = 0,
    this.isSyncing = false,
    this.backgroundTaskScheduled = false,
    this.lastSyncAt,
    this.statusMessage = 'Disabled',
    this.knownBlake3Hashes = const {},
  });

  PhotoBackupState copyWith({
    bool? enabled,
    bool? wifiOnly,
    String? targetRootId,
    int? queuedCount,
    int? uploadedCount,
    int? deduplicatedCount,
    bool? isSyncing,
    bool? backgroundTaskScheduled,
    DateTime? lastSyncAt,
    String? statusMessage,
    Set<String>? knownBlake3Hashes,
  }) {
    return PhotoBackupState(
      enabled: enabled ?? this.enabled,
      wifiOnly: wifiOnly ?? this.wifiOnly,
      targetRootId: targetRootId ?? this.targetRootId,
      queuedCount: queuedCount ?? this.queuedCount,
      uploadedCount: uploadedCount ?? this.uploadedCount,
      deduplicatedCount: deduplicatedCount ?? this.deduplicatedCount,
      isSyncing: isSyncing ?? this.isSyncing,
      backgroundTaskScheduled: backgroundTaskScheduled ?? this.backgroundTaskScheduled,
      lastSyncAt: lastSyncAt ?? this.lastSyncAt,
      statusMessage: statusMessage ?? this.statusMessage,
      knownBlake3Hashes: knownBlake3Hashes ?? this.knownBlake3Hashes,
    );
  }
}

class PhotoBackupNotifier extends Notifier<PhotoBackupState> {
  BackgroundBackupScheduler get _scheduler => ref.read(backgroundBackupSchedulerProvider);

  @override
  PhotoBackupState build() => const PhotoBackupState();

  void setEnabled(bool enabled) {
    state = state.copyWith(
      enabled: enabled,
      backgroundTaskScheduled: enabled,
      statusMessage: enabled
          ? (state.wifiOnly
              ? 'Auto-backup active (Wi-Fi only)'
              : 'Auto-backup active (Any network)')
          : 'Disabled',
    );
    if (enabled) {
      unawaited(
        _scheduler.schedulePeriodicBackup(
          wifiOnly: state.wifiOnly,
          targetRootId: state.targetRootId,
        ),
      );
    } else {
      unawaited(_scheduler.cancelPeriodicBackup());
    }
  }

  void setWifiOnly(bool wifiOnly) {
    state = state.copyWith(
      wifiOnly: wifiOnly,
      statusMessage: state.enabled
          ? (wifiOnly ? 'Auto-backup active (Wi-Fi only)' : 'Auto-backup active (Any network)')
          : 'Disabled',
    );
    if (state.enabled) {
      unawaited(
        _scheduler.schedulePeriodicBackup(
          wifiOnly: wifiOnly,
          targetRootId: state.targetRootId,
        ),
      );
    }
  }

  void setTargetRootId(String rootId) {
    final trimmed = rootId.trim();
    if (trimmed.isEmpty) return;
    state = state.copyWith(targetRootId: trimmed);
    if (state.enabled) {
      unawaited(
        _scheduler.schedulePeriodicBackup(
          wifiOnly: state.wifiOnly,
          targetRootId: trimmed,
        ),
      );
    }
  }

  void enqueuePhotos(int count) {
    if (count <= 0) return;
    state = state.copyWith(
      queuedCount: state.queuedCount + count,
      statusMessage: '${state.queuedCount + count} photo(s) queued for backup',
    );
  }

  /// Requests an immediate background task execution from Android WorkManager / iOS BGTaskScheduler.
  Future<bool> scheduleImmediateBackgroundRun() async {
    if (!state.enabled) {
      state = state.copyWith(statusMessage: 'Enable Photo Auto-Backup first');
      return false;
    }
    final scheduled = await _scheduler.scheduleImmediateBackup(
      wifiOnly: state.wifiOnly,
      targetRootId: state.targetRootId,
    );
    state = state.copyWith(
      backgroundTaskScheduled: scheduled || state.backgroundTaskScheduled,
      statusMessage: scheduled
          ? 'Background camera upload scheduled'
          : 'Background scheduler standby (foreground backup ready)',
    );
    return scheduled;
  }

  /// Queries Hub `/api/v1/sync/manifest` under `/MobileBackup` to seed known BLAKE3 hashes
  /// so already-uploaded camera-roll photos are skipped incrementally without re-transfer.
  Future<Set<String>> refreshRemoteKnownHashes() async {
    final api = ref.read(apiClientProvider);
    final merged = Set<String>.from(state.knownBlake3Hashes);
    try {
      final manifest = await api.getSyncManifest(
        state.targetRootId,
        prefix: '/MobileBackup',
      );
      for (final file in manifest.files) {
        if (file.fileBlake3.isNotEmpty) {
          merged.add(file.fileBlake3.toLowerCase());
        }
      }
      state = state.copyWith(knownBlake3Hashes: merged);
    } catch (_) {
      // Offline or older Hub without sync manifest falls back to local known hashes.
    }
    return merged;
  }

  Future<bool> runBackupNow({List<({String name, Uint8List bytes})> items = const []}) async {
    if (!state.enabled) {
      state = state.copyWith(statusMessage: 'Enable Photo Auto-Backup first');
      return false;
    }

    state = state.copyWith(
      isSyncing: true,
      statusMessage: 'Hashing & deduplicating camera roll...',
    );

    final api = ref.read(apiClientProvider);
    final knownHashes = await refreshRemoteKnownHashes();
    var completed = 0;
    var deduped = 0;

    for (final item in items) {
      final digestHex = blake3Hex(item.bytes).toLowerCase();
      if (knownHashes.contains(digestHex)) {
        deduped++;
        completed++;
        continue;
      }

      try {
        final upload = await api.initUploadSession(
          rootId: state.targetRootId,
          path: '/MobileBackup/${item.name}',
          totalSizeBytes: item.bytes.length,
          expectedBlake3: digestHex,
        );
        final chunkSize = max(1, upload.chunkSizeBytes);
        var chunkIndex = 0;
        for (var offset = 0; offset < item.bytes.length; offset += chunkSize) {
          final end = min(offset + chunkSize, item.bytes.length);
          final slice = Uint8List.sublistView(item.bytes, offset, end);
          await api.uploadChunk(
            uploadId: upload.uploadId,
            chunkIndex: chunkIndex++,
            offset: offset,
            bytes: slice,
          );
        }
        if (item.bytes.isEmpty) {
          await api.uploadChunk(
            uploadId: upload.uploadId,
            chunkIndex: 0,
            offset: 0,
            bytes: item.bytes,
          );
        }
        final commit = await api.commitUploadSession(upload.uploadId);
        knownHashes.add((commit.blake3Hex ?? digestHex).toLowerCase());
        completed++;
      } catch (_) {
        // Leave remaining queued items for retry when Hub connectivity returns.
      }
    }

    final uploadedNow = completed - deduped;
    final remaining = (state.queuedCount - completed).clamp(0, 100000);
    state = state.copyWith(
      isSyncing: false,
      queuedCount: remaining,
      uploadedCount: state.uploadedCount + uploadedNow,
      deduplicatedCount: state.deduplicatedCount + deduped,
      knownBlake3Hashes: Set<String>.unmodifiable(knownHashes),
      lastSyncAt: DateTime.now(),
      statusMessage: remaining == 0
          ? (deduped > 0
              ? 'Camera roll backed up ($deduped deduplicated via BLAKE3)'
              : 'Camera roll backed up')
          : '$remaining item(s) waiting for next sync',
    );
    return true;
  }
}
