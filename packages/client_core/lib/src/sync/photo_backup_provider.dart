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

/// Metadata for a photo or video discovered via Android MediaStore or iOS PhotoKit.
class NativeMediaAsset {
  final String id;
  final String name;
  final String contentUri;
  final String mimeType;
  final int sizeBytes;
  final int modifiedEpochMs;
  final String relativePath;

  const NativeMediaAsset({
    required this.id,
    required this.name,
    required this.contentUri,
    required this.mimeType,
    required this.sizeBytes,
    required this.modifiedEpochMs,
    this.relativePath = '',
  });

  factory NativeMediaAsset.fromMap(Map<dynamic, dynamic> map) {
    return NativeMediaAsset(
      id: (map['id'] ?? '').toString(),
      name: (map['name'] ?? 'unnamed').toString(),
      contentUri: (map['contentUri'] ?? '').toString(),
      mimeType: (map['mimeType'] ?? 'application/octet-stream').toString(),
      sizeBytes: (map['sizeBytes'] as num?)?.toInt() ?? 0,
      modifiedEpochMs: (map['modifiedEpochMs'] as num?)?.toInt() ?? 0,
      relativePath: (map['relativePath'] ?? '').toString(),
    );
  }
}

/// Result of an OS folder authorization picker (Android SAF or iOS UIDocumentPicker).
class SafFolderSelection {
  final String uri;
  final String displayName;

  const SafFolderSelection({required this.uri, required this.displayName});
}

/// Honest runtime declaration of platform background execution constraints.
class NativeBackgroundCapabilities {
  final String platform;
  final String scheduler;
  final int minPeriodicIntervalMinutes;
  final bool discretionaryOsScheduling;
  final bool supportsAlwaysOnServer;
  final bool supportsSafFolders;
  final String notes;

  const NativeBackgroundCapabilities({
    required this.platform,
    required this.scheduler,
    required this.minPeriodicIntervalMinutes,
    required this.discretionaryOsScheduling,
    required this.supportsAlwaysOnServer,
    required this.supportsSafFolders,
    required this.notes,
  });

  factory NativeBackgroundCapabilities.fromMap(Map<dynamic, dynamic> map) {
    return NativeBackgroundCapabilities(
      platform: (map['platform'] ?? 'unknown').toString(),
      scheduler: (map['scheduler'] ?? 'none').toString(),
      minPeriodicIntervalMinutes:
          (map['minPeriodicIntervalMinutes'] as num?)?.toInt() ?? 15,
      discretionaryOsScheduling: (map['discretionaryOsScheduling'] as bool?) ?? true,
      supportsAlwaysOnServer: (map['supportsAlwaysOnServer'] as bool?) ?? false,
      supportsSafFolders: (map['supportsSafFolders'] as bool?) ?? false,
      notes: (map['notes'] ?? '').toString(),
    );
  }
}

/// Native media scanner & OS folder bridge backed by:
/// - Android: `MediaStore` + `ACTION_OPEN_DOCUMENT_TREE` (SAF) + `WorkManager`
/// - iOS: `PHAsset` (PhotoKit) + `UIDocumentPickerViewController` + `BGProcessingTask`
abstract class NativeMediaScanner {
  Future<List<NativeMediaAsset>> scanCameraRoll({
    int sinceEpochMs = 0,
    int limit = 100,
  });

  Future<Uint8List?> readMediaAssetBytes(
    String contentUri, {
    int maxBytes = 128 * 1024 * 1024,
  });

  Future<bool> configureSyncCredentials({
    required String hubUrl,
    String? authToken,
    String? targetRootId,
  });

  Future<SafFolderSelection?> pickSafDirectory();

  Future<NativeBackgroundCapabilities?> getBackgroundCapabilities();
}

/// MethodChannel implementation of [NativeMediaScanner] sharing `com.umh.mobile/background_backup`.
class MethodChannelNativeMediaScanner implements NativeMediaScanner {
  static const MethodChannel _channel =
      MethodChannel('com.umh.mobile/background_backup');

  @override
  Future<List<NativeMediaAsset>> scanCameraRoll({
    int sinceEpochMs = 0,
    int limit = 100,
  }) async {
    try {
      final raw = await _channel.invokeMethod<List<dynamic>>('scanCameraRoll', {
        'sinceEpochMs': sinceEpochMs,
        'limit': limit,
      });
      if (raw == null) return const [];
      return raw
          .whereType<Map<dynamic, dynamic>>()
          .map(NativeMediaAsset.fromMap)
          .toList(growable: false);
    } on MissingPluginException {
      return const [];
    } on PlatformException {
      return const [];
    }
  }

  @override
  Future<Uint8List?> readMediaAssetBytes(
    String contentUri, {
    int maxBytes = 128 * 1024 * 1024,
  }) async {
    try {
      return await _channel.invokeMethod<Uint8List>('readMediaAssetBytes', {
        'contentUri': contentUri,
        'maxBytes': maxBytes,
      });
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  @override
  Future<bool> configureSyncCredentials({
    required String hubUrl,
    String? authToken,
    String? targetRootId,
  }) async {
    try {
      final result = await _channel.invokeMethod<dynamic>(
        'configureSyncCredentials',
        {
          'hubUrl': hubUrl,
          'authToken': authToken,
          'targetRootId': targetRootId,
        },
      );
      return result is bool ? result : true;
    } on MissingPluginException {
      return false;
    } on PlatformException {
      return false;
    }
  }

  @override
  Future<SafFolderSelection?> pickSafDirectory() async {
    try {
      final raw = await _channel.invokeMethod<Map<dynamic, dynamic>>(
        'pickSafDirectory',
      );
      if (raw == null) return null;
      final uri = (raw['uri'] ?? '').toString();
      if (uri.isEmpty) return null;
      return SafFolderSelection(
        uri: uri,
        displayName: (raw['displayName'] ?? 'Selected Folder').toString(),
      );
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  @override
  Future<NativeBackgroundCapabilities?> getBackgroundCapabilities() async {
    try {
      final raw = await _channel.invokeMethod<Map<dynamic, dynamic>>(
        'getBackgroundCapabilities',
      );
      if (raw == null) return null;
      return NativeBackgroundCapabilities.fromMap(raw);
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }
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
  NativeMediaScanner get _scanner => ref.read(nativeMediaScannerProvider);

  @override
  PhotoBackupState build() => const PhotoBackupState();

  /// Syncs the active Hub URL and auth token into Android WorkManager / iOS Keychain
  /// so background camera-roll workers can authenticate when woken by the OS.
  Future<bool> syncBackgroundCredentials({
    required String hubUrl,
    String? authToken,
  }) {
    return _scanner.configureSyncCredentials(
      hubUrl: hubUrl,
      authToken: authToken,
      targetRootId: state.targetRootId,
    );
  }

  /// Queries honest platform background capabilities (WorkManager vs BGProcessingTask).
  Future<NativeBackgroundCapabilities?> queryBackgroundCapabilities() {
    return _scanner.getBackgroundCapabilities();
  }

  /// Scans native Android `MediaStore` / iOS `PHAsset` for newly modified items since
  /// `lastSyncAt`, reads each asset lazily one at a time, deduplicates via BLAKE3 against
  /// `/api/v1/sync/manifest`, and uploads new items through the chunked upload API.
  Future<bool> scanAndBackupNativeCameraRoll({int limit = 100}) async {
    if (!state.enabled) {
      state = state.copyWith(statusMessage: 'Enable Photo Auto-Backup first');
      return false;
    }

    state = state.copyWith(
      isSyncing: true,
      statusMessage: 'Scanning device camera roll...',
    );

    final sinceMs = state.lastSyncAt?.millisecondsSinceEpoch ?? 0;
    final assets = await _scanner.scanCameraRoll(
      sinceEpochMs: sinceMs,
      limit: limit,
    );
    if (assets.isEmpty) {
      state = state.copyWith(
        isSyncing: false,
        lastSyncAt: DateTime.now(),
        statusMessage: 'Camera roll is up to date',
      );
      return true;
    }

    final api = ref.read(apiClientProvider);
    final knownHashes = await refreshRemoteKnownHashes();
    var completed = 0;
    var deduped = 0;
    var failed = 0;

    for (final asset in assets) {
      final bytes = await _scanner.readMediaAssetBytes(asset.contentUri);
      if (bytes == null) {
        failed++;
        continue;
      }

      final digestHex = blake3Hex(bytes).toLowerCase();
      if (knownHashes.contains(digestHex)) {
        deduped++;
        completed++;
        continue;
      }

      try {
        final upload = await api.initUploadSession(
          rootId: state.targetRootId,
          path: '/MobileBackup/${asset.name}',
          totalSizeBytes: bytes.length,
          expectedBlake3: digestHex,
        );
        final chunkSize = max(1, upload.chunkSizeBytes);
        var chunkIndex = 0;
        for (var offset = 0; offset < bytes.length; offset += chunkSize) {
          final end = min(offset + chunkSize, bytes.length);
          final slice = Uint8List.sublistView(bytes, offset, end);
          await api.uploadChunk(
            uploadId: upload.uploadId,
            chunkIndex: chunkIndex++,
            offset: offset,
            bytes: slice,
          );
        }
        if (bytes.isEmpty) {
          await api.uploadChunk(
            uploadId: upload.uploadId,
            chunkIndex: 0,
            offset: 0,
            bytes: bytes,
          );
        }
        final commit = await api.commitUploadSession(upload.uploadId);
        knownHashes.add((commit.blake3Hex ?? digestHex).toLowerCase());
        completed++;
      } catch (_) {
        failed++;
      }
    }

    final uploadedNow = completed - deduped;
    state = state.copyWith(
      isSyncing: false,
      queuedCount: failed,
      uploadedCount: state.uploadedCount + uploadedNow,
      deduplicatedCount: state.deduplicatedCount + deduped,
      knownBlake3Hashes: Set<String>.unmodifiable(knownHashes),
      lastSyncAt: DateTime.now(),
      statusMessage: failed == 0
          ? (deduped > 0
              ? 'Camera roll backed up ($uploadedNow new, $deduped deduplicated via BLAKE3)'
              : 'Camera roll backed up ($uploadedNow new)')
          : '$failed camera-roll item(s) waiting for retry',
    );
    return failed == 0;
  }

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
