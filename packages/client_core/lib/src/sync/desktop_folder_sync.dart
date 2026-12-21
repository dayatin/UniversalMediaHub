import 'dart:async';
import 'dart:io';
import 'dart:typed_data';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;
import '../api/api_client.dart';
import '../models/files.dart';
import '../providers/providers.dart';
import 'blake3.dart';
import 'conflict_resolver.dart';
import 'selective_sync_coordinator.dart';

class DesktopSyncConflictRecord {
  final String pairId;
  final String relPath;
  final String? conflictBranchPath;
  final String? archivedVersionPath;
  final String? localBlake3;
  final String? remoteBlake3;
  final int conflictCase;
  final String description;
  final DateTime detectedAt;

  const DesktopSyncConflictRecord({
    required this.pairId,
    required this.relPath,
    this.conflictBranchPath,
    this.archivedVersionPath,
    this.localBlake3,
    this.remoteBlake3,
    required this.conflictCase,
    required this.description,
    required this.detectedAt,
  });
}

class SyncRunSummary {
  final String pairId;
  final int pushedCount;
  final int pulledCount;
  final int unchangedCount;
  final int archivedVersionsCount;
  final int conflictsCount;
  final int bytesTransferred;
  final int bytesReused;
  final DateTime completedAt;

  const SyncRunSummary({
    required this.pairId,
    this.pushedCount = 0,
    this.pulledCount = 0,
    this.unchangedCount = 0,
    this.archivedVersionsCount = 0,
    this.conflictsCount = 0,
    this.bytesTransferred = 0,
    this.bytesReused = 0,
    required this.completedAt,
  });
}

class DesktopFolderSyncState {
  final String deviceId;
  final List<SelectiveFolderPair> pairs;
  final bool isSyncing;
  final bool autoSyncEnabled;
  final int activeWatcherCount;
  final String statusMessage;
  final String? errorMessage;
  final SyncRunSummary? lastSummary;
  final List<DesktopSyncConflictRecord> conflicts;

  const DesktopFolderSyncState({
    this.deviceId = 'desktop-umh',
    this.pairs = const [],
    this.isSyncing = false,
    this.autoSyncEnabled = true,
    this.activeWatcherCount = 0,
    this.statusMessage = 'No synced folders configured',
    this.errorMessage,
    this.lastSummary,
    this.conflicts = const [],
  });

  DesktopFolderSyncState copyWith({
    String? deviceId,
    List<SelectiveFolderPair>? pairs,
    bool? isSyncing,
    bool? autoSyncEnabled,
    int? activeWatcherCount,
    String? statusMessage,
    String? errorMessage,
    SyncRunSummary? lastSummary,
    List<DesktopSyncConflictRecord>? conflicts,
    bool clearError = false,
  }) {
    return DesktopFolderSyncState(
      deviceId: deviceId ?? this.deviceId,
      pairs: pairs ?? this.pairs,
      isSyncing: isSyncing ?? this.isSyncing,
      autoSyncEnabled: autoSyncEnabled ?? this.autoSyncEnabled,
      activeWatcherCount: activeWatcherCount ?? this.activeWatcherCount,
      statusMessage: statusMessage ?? this.statusMessage,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
      lastSummary: lastSummary ?? this.lastSummary,
      conflicts: conflicts ?? this.conflicts,
    );
  }
}

/// Cross-device Desktop BLAKE3 delta folder sync notifier with conflict-safe `.umh-versions` snapshots
/// and live `Directory.watch` debounced auto-sync triggers.
class DesktopFolderSyncNotifier extends Notifier<DesktopFolderSyncState> {
  SelectiveSyncCoordinator? _coordinator;
  final Map<String, Map<String, String>> _baselineJournal = {}; // pairId -> (relPath -> blake3)
  final Map<String, StreamSubscription<FileSystemEvent>> _watchers = {};
  final Map<String, Timer> _debounceTimers = {};
  Duration watchDebounceDuration = const Duration(milliseconds: 1200);

  ApiClient get _apiClient => ref.read(apiClientProvider);

  SelectiveSyncCoordinator _ensureCoordinator() {
    final existing = _coordinator;
    if (existing != null && existing.deviceId == state.deviceId) {
      return existing;
    }
    existing?.dispose();
    final created = SelectiveSyncCoordinator(
      apiClient: _apiClient,
      deviceId: state.deviceId,
    );
    _coordinator = created;
    return created;
  }

  @override
  DesktopFolderSyncState build() {
    ref.onDispose(() {
      _stopAllWatchers();
      _coordinator?.dispose();
      _coordinator = null;
    });
    return const DesktopFolderSyncState();
  }

  /// Starts a live recursive `Directory.watch` subscription for [pairId] that triggers
  /// a debounced [syncPairNow] whenever non-reserved files change on disk.
  bool startWatchingPair(String pairId) {
    final idx = state.pairs.indexWhere((p) => p.pairId == pairId);
    if (idx < 0) return false;
    final pair = state.pairs[idx];
    if (!pair.enabled || !state.autoSyncEnabled) return false;
    if (_watchers.containsKey(pairId)) return true;

    final dir = Directory(pair.localDirectoryPath);
    if (!dir.existsSync()) return false;

    try {
      final sub = dir.watch(recursive: true).listen((event) {
        final relOs = p.relative(event.path, from: dir.path);
        final relPosix = '/${p.split(relOs).join('/')}';
        if (_isReservedSyncName(relPosix)) return;
        _scheduleDebouncedSync(pairId);
      });
      _watchers[pairId] = sub;
      state = state.copyWith(activeWatcherCount: _watchers.length);
      return true;
    } catch (_) {
      return false;
    }
  }

  void stopWatchingPair(String pairId) {
    _debounceTimers.remove(pairId)?.cancel();
    final sub = _watchers.remove(pairId);
    if (sub != null) {
      unawaited(sub.cancel());
      state = state.copyWith(activeWatcherCount: _watchers.length);
    }
  }

  void _stopAllWatchers() {
    for (final timer in _debounceTimers.values) {
      timer.cancel();
    }
    _debounceTimers.clear();
    for (final sub in _watchers.values) {
      unawaited(sub.cancel());
    }
    _watchers.clear();
  }

  void _scheduleDebouncedSync(String pairId) {
    _debounceTimers[pairId]?.cancel();
    _debounceTimers[pairId] = Timer(watchDebounceDuration, () {
      _debounceTimers.remove(pairId);
      if (!state.autoSyncEnabled || state.isSyncing) return;
      unawaited(syncPairNow(pairId));
    });
  }

  void setDeviceId(String deviceId) {
    final clean = deviceId.trim();
    if (clean.isEmpty) return;
    state = state.copyWith(deviceId: clean);
  }

  void setAutoSyncEnabled(bool enabled) {
    if (!enabled) {
      _stopAllWatchers();
    }
    state = state.copyWith(
      autoSyncEnabled: enabled,
      activeWatcherCount: _watchers.length,
      statusMessage: enabled
          ? 'Automatic BLAKE3 delta sync active'
          : 'Automatic folder sync paused',
    );
    if (enabled) {
      for (final pair in state.pairs) {
        if (pair.enabled) {
          startWatchingPair(pair.pairId);
        }
      }
    }
  }

  SelectiveFolderPair addFolderPair({
    required String localDirectoryPath,
    required String remoteRootId,
    String remoteVirtualPath = '/',
    int syncIntervalSeconds = 60,
    bool watchLive = false,
  }) {
    final normalizedVfs = _normalizeVfsPrefix(remoteVirtualPath);
    final pairId = 'pair_${DateTime.now().microsecondsSinceEpoch}';
    final pair = SelectiveFolderPair(
      pairId: pairId,
      localDirectoryPath: localDirectoryPath,
      remoteRootId: remoteRootId,
      remoteVirtualPath: normalizedVfs,
      enabled: true,
      syncIntervalSeconds: syncIntervalSeconds,
    );
    _ensureCoordinator().registerPair(pair);
    _baselineJournal.putIfAbsent(pairId, () => {});
    final updated = [...state.pairs, pair];
    state = state.copyWith(
      pairs: updated,
      clearError: true,
      statusMessage: '${updated.length} folder pair(s) configured',
    );
    if (watchLive && state.autoSyncEnabled) {
      startWatchingPair(pairId);
    }
    return pair;
  }

  void removeFolderPair(String pairId) {
    stopWatchingPair(pairId);
    _ensureCoordinator().removePair(pairId);
    _baselineJournal.remove(pairId);
    final updated = state.pairs.where((pair) => pair.pairId != pairId).toList();
    final remainingConflicts =
        state.conflicts.where((c) => c.pairId != pairId).toList();
    state = state.copyWith(
      pairs: updated,
      conflicts: remainingConflicts,
      activeWatcherCount: _watchers.length,
      statusMessage: updated.isEmpty
          ? 'No synced folders configured'
          : '${updated.length} folder pair(s) configured',
    );
  }

  void togglePairEnabled(String pairId, bool enabled) {
    final coord = _ensureCoordinator();
    final updated = state.pairs.map((pair) {
      if (pair.pairId != pairId) return pair;
      final next = pair.copyWith(enabled: enabled);
      coord.registerPair(next);
      return next;
    }).toList();
    state = state.copyWith(pairs: updated);
    if (!enabled) {
      stopWatchingPair(pairId);
    }
  }

  /// Lists preserved `.umh-versions` snapshots inside [localDirectoryPath].
  static Future<List<File>> listLocalVersionSnapshots(String localDirectoryPath) async {
    final versionsDir = Directory(p.join(localDirectoryPath, '.umh-versions'));
    if (!await versionsDir.exists()) return const [];
    final out = <File>[];
    await for (final entity in versionsDir.list(recursive: true, followLinks: false)) {
      if (entity is File) {
        out.add(entity);
      }
    }
    out.sort((a, b) => a.path.compareTo(b.path));
    return out;
  }

  Future<SyncRunSummary?> syncPairNow(String pairId) async {
    final idx = state.pairs.indexWhere((pair) => pair.pairId == pairId);
    if (idx < 0) return null;
    final pair = state.pairs[idx];
    if (!pair.enabled) {
      state = state.copyWith(statusMessage: 'Folder pair is paused');
      return null;
    }

    state = state.copyWith(
      isSyncing: true,
      clearError: true,
      statusMessage: 'Scanning ${p.basename(pair.localDirectoryPath)} with BLAKE3...',
    );

    try {
      final coord = _ensureCoordinator();
      coord.registerPair(pair);

      final localDir = Directory(pair.localDirectoryPath);
      if (!await localDir.exists()) {
        await localDir.create(recursive: true);
      }

      final scannedLocal = await _scanLocalDirectory(localDir);
      final localHashes = <String, String?>{
        for (final entry in scannedLocal.entries) entry.key: entry.value.fileBlake3,
      };

      final manifest = await _apiClient.getSyncManifest(
        pair.remoteRootId,
        prefix: pair.remoteVirtualPath,
      );
      final remoteByRel = <String, SyncFileEntry>{};
      final remoteHashes = <String, String?>{};
      for (final file in manifest.files) {
        final rel = _stripPrefix(file.relPath, pair.remoteVirtualPath);
        if (rel.isEmpty || _isReservedSyncName(rel)) continue;
        remoteByRel[rel] = file;
        remoteHashes[rel] = file.fileBlake3;
      }

      final baseline = _baselineJournal.putIfAbsent(pair.pairId, () => {});
      final allPaths = <String>{
        ...localHashes.keys,
        ...remoteHashes.keys,
        ...baseline.keys,
      }.toList()
        ..sort();

      var pushed = 0;
      var pulled = 0;
      var unchanged = 0;
      var archivedCount = 0;
      var bytesTransferred = 0;
      var bytesReused = 0;
      final newConflicts = <DesktopSyncConflictRecord>[
        ...state.conflicts.where((c) => c.pairId != pair.pairId),
      ];

      for (final relPath in allPaths) {
        final baseHash = baseline[relPath];
        final localData = scannedLocal[relPath];
        final localHash = localData?.fileBlake3;
        final remoteEntry = remoteByRel[relPath];
        final remoteHash = remoteEntry?.fileBlake3;

        final eval = coord.evaluate3WaySync(
          relativePath: relPath,
          baseHash: baseHash,
          localHash: localHash,
          remoteHash: remoteHash,
        );

        switch (eval.action) {
          case SyncActionType.none:
            if (localHash == null && remoteHash == null) {
              baseline.remove(relPath);
            } else if (localHash != null) {
              baseline[relPath] = localHash;
              unchanged++;
            }
            break;

          case SyncActionType.updateBaseOnly:
            if (localHash != null) {
              baseline[relPath] = localHash;
              unchanged++;
            }
            break;

          case SyncActionType.pushLocalToRemote:
            if (localData == null) {
              // Local deleted cleanly since baseHash while remote stayed at baseHash;
              // record deletion in journal and leave archive safety intact on remote unless deleted.
              baseline.remove(relPath);
              break;
            }
            final uploadResp = await _pushFileDelta(
              pair: pair,
              relPath: relPath,
              localData: localData,
              remoteEntry: remoteEntry,
              expectedBaseBlake3: baseHash,
            );
            bytesTransferred += uploadResp.bytesTransferred;
            bytesReused += uploadResp.bytesReused;
            if (uploadResp.status == 'conflict_preserved') {
              final archived = await _archiveLocalToVersions(pair.localDirectoryPath, relPath);
              if (archived != null) archivedCount++;
              newConflicts.add(
                DesktopSyncConflictRecord(
                  pairId: pair.pairId,
                  relPath: relPath,
                  conflictBranchPath: uploadResp.conflictPath,
                  archivedVersionPath: archived,
                  localBlake3: localData.fileBlake3,
                  remoteBlake3: remoteHash,
                  conflictCase: 5,
                  description:
                      'Remote diverged before push; preserved server branch and archived local snapshot.',
                  detectedAt: DateTime.now(),
                ),
              );
            } else {
              baseline[relPath] = uploadResp.fileBlake3;
              pushed++;
            }
            break;

          case SyncActionType.pullRemoteToLocal:
            if (remoteEntry == null) {
              // Remote was deleted while local was unmodified: archive local file safely into .umh-versions before removing!
              final archived = await _archiveLocalToVersions(pair.localDirectoryPath, relPath);
              if (archived != null) archivedCount++;
              final localFile = File(_joinLocalPath(pair.localDirectoryPath, relPath));
              if (await localFile.exists()) {
                await localFile.delete();
              }
              baseline.remove(relPath);
              pulled++;
              break;
            }
            final pullStats = await _pullRemoteWithDelta(
              pair: pair,
              relPath: relPath,
              localData: localData,
              remoteEntry: remoteEntry,
            );
            bytesTransferred += pullStats.bytesTransferred;
            bytesReused += pullStats.bytesReused;
            if (pullStats.archivedPath != null) archivedCount++;
            baseline[relPath] = remoteEntry.fileBlake3;
            pulled++;
            break;

          case SyncActionType.branchConflict:
            // Preserve local snapshot into .umh-versions AND pull remote under .conflict-<device>-<ts>
            final archivedConflict = await _archiveLocalToVersions(
              pair.localDirectoryPath,
              relPath,
            );
            if (archivedConflict != null) archivedCount++;

            String? conflictSiblingRel;
            if (remoteEntry != null) {
              conflictSiblingRel = coord.generateConflictPath(relPath, DateTime.now());
              final pullRes = await _apiClient.pullSyncDelta(
                rootId: pair.remoteRootId,
                path: remoteEntry.relPath,
                chunkSize: remoteEntry.chunkSize,
              );
              final assembled = _assembleChunks(pullRes);
              bytesTransferred += pullRes.bytesTransferred;
              await _atomicWriteLocalFile(pair.localDirectoryPath, conflictSiblingRel, assembled);
            }

            if (localData != null) {
              final pushResp = await _pushFileDelta(
                pair: pair,
                relPath: relPath,
                localData: localData,
                remoteEntry: remoteEntry,
                expectedBaseBlake3: null, // Trigger deterministic Hub .conflict preservation!
              );
              bytesTransferred += pushResp.bytesTransferred;
              bytesReused += pushResp.bytesReused;
              conflictSiblingRel ??= pushResp.conflictPath;
            }

            newConflicts.add(
              DesktopSyncConflictRecord(
                pairId: pair.pairId,
                relPath: relPath,
                conflictBranchPath: conflictSiblingRel,
                archivedVersionPath: archivedConflict,
                localBlake3: localHash,
                remoteBlake3: remoteHash,
                conflictCase: eval.conflictCase,
                description: eval.description,
                detectedAt: DateTime.now(),
              ),
            );
            break;

          case SyncActionType.resurrectOrArchive:
            // Case 6: deletion vs modification -> never discard modified copy; archive/resurrect safely
            String? archivedCase6;
            if (localData != null) {
              archivedCase6 = await _archiveLocalToVersions(pair.localDirectoryPath, relPath);
              if (archivedCase6 != null) archivedCount++;
              final pushResp = await _pushFileDelta(
                pair: pair,
                relPath: relPath,
                localData: localData,
                remoteEntry: remoteEntry,
                expectedBaseBlake3: baseHash,
              );
              bytesTransferred += pushResp.bytesTransferred;
              bytesReused += pushResp.bytesReused;
              baseline[relPath] = localData.fileBlake3;
              pushed++;
            } else if (remoteEntry != null) {
              final pullStats = await _pullRemoteWithDelta(
                pair: pair,
                relPath: relPath,
                localData: null,
                remoteEntry: remoteEntry,
              );
              bytesTransferred += pullStats.bytesTransferred;
              bytesReused += pullStats.bytesReused;
              if (pullStats.archivedPath != null) archivedCount++;
              baseline[relPath] = remoteEntry.fileBlake3;
              pulled++;
            }
            newConflicts.add(
              DesktopSyncConflictRecord(
                pairId: pair.pairId,
                relPath: relPath,
                archivedVersionPath: archivedCase6,
                localBlake3: localHash,
                remoteBlake3: remoteHash,
                conflictCase: 6,
                description: eval.description,
                detectedAt: DateTime.now(),
              ),
            );
            break;
        }
      }

      final now = DateTime.now();
      final updatedPairs = List<SelectiveFolderPair>.from(state.pairs);
      updatedPairs[idx] = pair.copyWith(lastSyncTimestamp: now);

      final summary = SyncRunSummary(
        pairId: pair.pairId,
        pushedCount: pushed,
        pulledCount: pulled,
        unchangedCount: unchanged,
        archivedVersionsCount: archivedCount,
        conflictsCount: newConflicts.where((c) => c.pairId == pair.pairId).length,
        bytesTransferred: bytesTransferred,
        bytesReused: bytesReused,
        completedAt: now,
      );

      state = state.copyWith(
        pairs: updatedPairs,
        isSyncing: false,
        lastSummary: summary,
        conflicts: newConflicts,
        statusMessage:
            'Synced: $pushed pushed, $pulled pulled, $unchanged unchanged ($archivedCount archived to .umh-versions)',
      );
      return summary;
    } catch (e) {
      state = state.copyWith(
        isSyncing: false,
        errorMessage: 'Folder sync failed: $e',
        statusMessage: 'Folder sync failed',
      );
      return null;
    }
  }

  /// Resolves a recorded conflict via [ConflictResolver] and dismisses it from pending conflicts.
  Future<ConflictResolutionDecision?> resolveConflict(
    DesktopSyncConflictRecord conflict,
    ConflictChoice choice,
  ) async {
    final resolver = ConflictResolver(deviceId: state.deviceId);
    final decision = resolver.resolve(
      item: ConflictItem(
        relativePath: conflict.relPath,
        localSizeBytes: 0,
        localModifiedAt: conflict.detectedAt,
        localHash: conflict.localBlake3 ?? '',
        remoteSizeBytes: 0,
        remoteModifiedAt: conflict.detectedAt,
        remoteHash: conflict.remoteBlake3 ?? '',
        conflictCase: conflict.conflictCase,
      ),
      choice: choice,
      customBranchName: conflict.conflictBranchPath,
    );

    final remaining = state.conflicts
        .where((c) => !(c.pairId == conflict.pairId && c.relPath == conflict.relPath))
        .toList();
    state = state.copyWith(
      conflicts: remaining,
      statusMessage: decision.description,
    );
    return decision;
  }

  Future<SyncDeltaUploadResponse> _pushFileDelta({
    required SelectiveFolderPair pair,
    required String relPath,
    required _ScannedLocalFile localData,
    required SyncFileEntry? remoteEntry,
    required String? expectedBaseBlake3,
  }) async {
    final remoteChunkByHash = <String, SyncChunkMeta>{};
    if (remoteEntry != null) {
      for (final chunk in remoteEntry.chunks) {
        remoteChunkByHash.putIfAbsent(chunk.blake3, () => chunk);
      }
    }

    final ops = <SyncDeltaOp>[];
    for (final localChunk in localData.chunks) {
      final matchedRemote = remoteChunkByHash[localChunk.blake3];
      if (matchedRemote != null && matchedRemote.len == localChunk.len) {
        ops.add(
          SyncDeltaOp.reuseExisting(
            sourceOffset: matchedRemote.offset,
            len: matchedRemote.len,
            blake3: matchedRemote.blake3,
          ),
        );
      } else {
        final slice = Uint8List.sublistView(
          localData.bytes,
          localChunk.offset,
          localChunk.offset + localChunk.len,
        );
        ops.add(SyncDeltaOp.inline(bytes: slice, blake3: localChunk.blake3));
      }
    }

    final targetVfs = _joinVfsPath(pair.remoteVirtualPath, relPath);
    return _apiClient.pushSyncDelta(
      SyncDeltaUploadRequest(
        rootId: pair.remoteRootId,
        relPath: targetVfs,
        totalSizeBytes: localData.bytes.length,
        chunkSize: defaultSyncChunkSizeBytes,
        expectedBaseBlake3: expectedBaseBlake3,
        finalBlake3: localData.fileBlake3,
        deviceId: state.deviceId,
        ops: ops,
      ),
    );
  }

  Future<({int bytesTransferred, int bytesReused, String? archivedPath})> _pullRemoteWithDelta({
    required SelectiveFolderPair pair,
    required String relPath,
    required _ScannedLocalFile? localData,
    required SyncFileEntry remoteEntry,
  }) async {
    final localChunkByOffsetAndHash = <(int, String), SyncChunkMeta>{};
    if (localData != null) {
      for (final lc in localData.chunks) {
        localChunkByOffsetAndHash[(lc.offset, lc.blake3)] = lc;
      }
    }

    final missingIndices = <int>[];
    var reusedBytes = 0;
    for (final rc in remoteEntry.chunks) {
      if (localChunkByOffsetAndHash.containsKey((rc.offset, rc.blake3))) {
        reusedBytes += rc.len;
      } else {
        missingIndices.add(rc.index);
      }
    }

    // Pull all missing chunks (or all chunks if remote chunk list is empty/0-byte).
    final pulledChunks = <int, Uint8List>{};
    var transferredBytes = 0;
    if (remoteEntry.sizeBytes > 0 &&
        (remoteEntry.chunks.isEmpty || missingIndices.isNotEmpty)) {
      final pullResp = await _apiClient.pullSyncDelta(
        rootId: pair.remoteRootId,
        path: remoteEntry.relPath,
        chunks: remoteEntry.chunks.isEmpty ? null : missingIndices,
        chunkSize: remoteEntry.chunkSize,
      );
      transferredBytes = pullResp.bytesTransferred;
      for (final chunk in pullResp.chunks) {
        pulledChunks[chunk.index] = chunk.bytes;
      }
    }

    final builder = BytesBuilder(copy: false);
    if (remoteEntry.chunks.isEmpty) {
      final sortedKeys = pulledChunks.keys.toList()..sort();
      for (final k in sortedKeys) {
        builder.add(pulledChunks[k]!);
      }
    } else {
      for (final rc in remoteEntry.chunks) {
        final downloaded = pulledChunks[rc.index];
        if (downloaded != null) {
          builder.add(downloaded);
        } else if (localData != null) {
          builder.add(
            Uint8List.sublistView(localData.bytes, rc.offset, rc.offset + rc.len),
          );
        }
      }
    }

    final finalBytes = builder.takeBytes();
    final actualHash = blake3Hex(finalBytes);
    if (actualHash != remoteEntry.fileBlake3) {
      throw StateError(
        'Pulled file $relPath failed BLAKE3 integrity check (expected ${remoteEntry.fileBlake3}, got $actualHash)',
      );
    }

    final archivedPath = await _archiveLocalToVersions(pair.localDirectoryPath, relPath);
    await _atomicWriteLocalFile(pair.localDirectoryPath, relPath, finalBytes);
    return (
      bytesTransferred: transferredBytes,
      bytesReused: reusedBytes,
      archivedPath: archivedPath,
    );
  }

  static Uint8List _assembleChunks(SyncDeltaPullResponse pullResp) {
    final chunks = List<SyncChunkData>.from(pullResp.chunks)
      ..sort((a, b) => a.index.compareTo(b.index));
    final builder = BytesBuilder(copy: false);
    for (final c in chunks) {
      builder.add(c.bytes);
    }
    return builder.takeBytes();
  }

  Future<Map<String, _ScannedLocalFile>> _scanLocalDirectory(Directory rootDir) async {
    final result = <String, _ScannedLocalFile>{};
    final rootAbs = rootDir.path;
    await for (final entity in rootDir.list(recursive: true, followLinks: false)) {
      if (entity is! File) continue;
      final relOs = p.relative(entity.path, from: rootAbs);
      final relPosix = '/${p.split(relOs).join('/')}';
      if (_isReservedSyncName(relPosix)) continue;
      final bytes = await entity.readAsBytes();
      final manifest = computeBlake3Manifest(bytes);
      result[relPosix] = _ScannedLocalFile(
        relPath: relPosix,
        bytes: bytes,
        fileBlake3: manifest.fileBlake3,
        chunks: manifest.chunks,
      );
    }
    return result;
  }

  Future<String?> _archiveLocalToVersions(String rootPath, String relPath) async {
    final existingFile = File(_joinLocalPath(rootPath, relPath));
    if (!await existingFile.exists()) return null;

    final cleanRel = relPath.startsWith('/') ? relPath.substring(1) : relPath;
    final epoch = DateTime.now().millisecondsSinceEpoch;
    final versionTarget = File(p.join(rootPath, '.umh-versions', '$cleanRel.$epoch.bak'));
    await versionTarget.parent.create(recursive: true);
    await versionTarget.writeAsBytes(await existingFile.readAsBytes(), flush: true);
    return versionTarget.path;
  }

  Future<void> _atomicWriteLocalFile(
    String rootPath,
    String relPath,
    Uint8List bytes,
  ) async {
    final destFile = File(_joinLocalPath(rootPath, relPath));
    await destFile.parent.create(recursive: true);
    final tmpFile = File(
      p.join(destFile.parent.path, '.umh_sync_tmp_${DateTime.now().microsecondsSinceEpoch}'),
    );
    await tmpFile.writeAsBytes(bytes, flush: true);
    if (await destFile.exists()) {
      await destFile.delete();
    }
    await tmpFile.rename(destFile.path);
  }

  static bool _isReservedSyncName(String relPosix) {
    final segments = relPosix.split('/').where((s) => s.isNotEmpty);
    for (final seg in segments) {
      if (seg == '.umh-versions' ||
          seg == '.umh-staging' ||
          seg.startsWith('.umh_sync_tmp_')) {
        return true;
      }
    }
    return false;
  }

  static String _normalizeVfsPrefix(String prefix) {
    final trimmed = prefix.trim().replaceAll('\\', '/');
    if (trimmed.isEmpty || trimmed == '/') return '/';
    final withLeading = trimmed.startsWith('/') ? trimmed : '/$trimmed';
    return withLeading.endsWith('/')
        ? withLeading.substring(0, withLeading.length - 1)
        : withLeading;
  }

  static String _stripPrefix(String vfsPath, String prefix) {
    if (prefix == '/') {
      return vfsPath.startsWith('/') ? vfsPath : '/$vfsPath';
    }
    if (!vfsPath.startsWith(prefix)) return vfsPath;
    final stripped = vfsPath.substring(prefix.length);
    if (stripped.isEmpty) return '';
    return stripped.startsWith('/') ? stripped : '/$stripped';
  }

  static String _joinVfsPath(String prefix, String relPath) {
    final cleanRel = relPath.startsWith('/') ? relPath : '/$relPath';
    if (prefix == '/') return cleanRel;
    return '$prefix$cleanRel';
  }

  static String _joinLocalPath(String rootPath, String relPosix) {
    final segments = relPosix.split('/').where((s) => s.isNotEmpty).toList();
    return p.joinAll([rootPath, ...segments]);
  }
}

class _ScannedLocalFile {
  final String relPath;
  final Uint8List bytes;
  final String fileBlake3;
  final List<SyncChunkMeta> chunks;

  const _ScannedLocalFile({
    required this.relPath,
    required this.bytes,
    required this.fileBlake3,
    required this.chunks,
  });
}
