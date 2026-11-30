import 'dart:async';
import '../api/api_client.dart';

enum SyncFileStatus {
  inSync,
  pendingPush,
  pendingPull,
  reconciled,
  conflict,
  deleted,
}

class SyncJournalEntry {
  final String relativePath;
  final String? baseBlake3;
  final String? localBlake3;
  final String? remoteBlake3;
  final SyncFileStatus status;
  final DateTime lastReconciledAt;

  const SyncJournalEntry({
    required this.relativePath,
    this.baseBlake3,
    this.localBlake3,
    this.remoteBlake3,
    required this.status,
    required this.lastReconciledAt,
  });

  SyncJournalEntry copyWith({
    String? relativePath,
    String? baseBlake3,
    String? localBlake3,
    String? remoteBlake3,
    SyncFileStatus? status,
    DateTime? lastReconciledAt,
  }) {
    return SyncJournalEntry(
      relativePath: relativePath ?? this.relativePath,
      baseBlake3: baseBlake3 ?? this.baseBlake3,
      localBlake3: localBlake3 ?? this.localBlake3,
      remoteBlake3: remoteBlake3 ?? this.remoteBlake3,
      status: status ?? this.status,
      lastReconciledAt: lastReconciledAt ?? this.lastReconciledAt,
    );
  }
}

class SelectiveFolderPair {
  final String pairId;
  final String localDirectoryPath;
  final String remoteRootId;
  final String remoteVirtualPath;
  final bool enabled;
  final DateTime? lastSyncTimestamp;
  final int syncIntervalSeconds;

  const SelectiveFolderPair({
    required this.pairId,
    required this.localDirectoryPath,
    required this.remoteRootId,
    required this.remoteVirtualPath,
    this.enabled = true,
    this.lastSyncTimestamp,
    this.syncIntervalSeconds = 60,
  });

  SelectiveFolderPair copyWith({
    String? pairId,
    String? localDirectoryPath,
    String? remoteRootId,
    String? remoteVirtualPath,
    bool? enabled,
    DateTime? lastSyncTimestamp,
    int? syncIntervalSeconds,
  }) {
    return SelectiveFolderPair(
      pairId: pairId ?? this.pairId,
      localDirectoryPath: localDirectoryPath ?? this.localDirectoryPath,
      remoteRootId: remoteRootId ?? this.remoteRootId,
      remoteVirtualPath: remoteVirtualPath ?? this.remoteVirtualPath,
      enabled: enabled ?? this.enabled,
      lastSyncTimestamp: lastSyncTimestamp ?? this.lastSyncTimestamp,
      syncIntervalSeconds: syncIntervalSeconds ?? this.syncIntervalSeconds,
    );
  }
}

enum SyncActionType {
  none,
  pushLocalToRemote,
  pullRemoteToLocal,
  updateBaseOnly,
  branchConflict,
  resurrectOrArchive,
}

class SyncEvaluationResult {
  final String relativePath;
  final int conflictCase; // 1 to 6
  final SyncActionType action;
  final String description;

  const SyncEvaluationResult({
    required this.relativePath,
    required this.conflictCase,
    required this.action,
    required this.description,
  });
}

class SelectiveSyncCoordinator {
  final ApiClient apiClient;
  final String deviceId;

  final Map<String, SelectiveFolderPair> _pairs = {};
  final Map<String, Map<String, SyncJournalEntry>> _journals = {}; // pairId -> (path -> entry)

  final StreamController<SyncEvaluationResult> _eventController =
      StreamController<SyncEvaluationResult>.broadcast();

  SelectiveSyncCoordinator({
    required this.apiClient,
    required this.deviceId,
  });

  Stream<SyncEvaluationResult> get eventStream => _eventController.stream;
  List<SelectiveFolderPair> get configuredPairs => _pairs.values.toList();

  void registerPair(SelectiveFolderPair pair) {
    _pairs[pair.pairId] = pair;
    _journals.putIfAbsent(pair.pairId, () => {});
  }

  void removePair(String pairId) {
    _pairs.remove(pairId);
    _journals.remove(pairId);
  }

  Map<String, SyncJournalEntry> getJournal(String pairId) {
    return Map.unmodifiable(_journals[pairId] ?? const {});
  }

  /// Evaluates 3-way conflict logic based on Section 7 of HYBRID_NETWORKING_SYNC_ARCHITECTURE.md
  SyncEvaluationResult evaluate3WaySync({
    required String relativePath,
    required String? baseHash,
    required String? localHash,
    required String? remoteHash,
  }) {
    // Case 1: L == B and R == B (No modifications, in sync)
    if (localHash == baseHash && remoteHash == baseHash) {
      return SyncEvaluationResult(
        relativePath: relativePath,
        conflictCase: 1,
        action: SyncActionType.none,
        description: 'Files are identical across base, local, and remote (In sync)',
      );
    }

    // Case 2: L != B and R == B (Local modified; Remote clean -> Push Local to Remote)
    if (localHash != baseHash && remoteHash == baseHash) {
      return SyncEvaluationResult(
        relativePath: relativePath,
        conflictCase: 2,
        action: SyncActionType.pushLocalToRemote,
        description: 'Local file modified while remote is clean -> Push Local to Remote',
      );
    }

    // Case 3: L == B and R != B (Remote modified; Local clean -> Pull Remote to Local)
    if (localHash == baseHash && remoteHash != baseHash) {
      return SyncEvaluationResult(
        relativePath: relativePath,
        conflictCase: 3,
        action: SyncActionType.pullRemoteToLocal,
        description: 'Remote file modified while local is clean -> Pull Remote to Local',
      );
    }

    // Case 4: L != B and R != B and L == R (Identical concurrent changes)
    if (localHash != baseHash && remoteHash != baseHash && localHash == remoteHash) {
      return SyncEvaluationResult(
        relativePath: relativePath,
        conflictCase: 4,
        action: SyncActionType.updateBaseOnly,
        description: 'Identical concurrent modifications -> Reconciled, update base',
      );
    }

    // Case 6: Deletion conflict (One modified, other deleted)
    if ((localHash == null && remoteHash != null && remoteHash != baseHash) ||
        (remoteHash == null && localHash != null && localHash != baseHash)) {
      return SyncEvaluationResult(
        relativePath: relativePath,
        conflictCase: 6,
        action: SyncActionType.resurrectOrArchive,
        description: 'Deletion vs modification conflict -> Resurrect and archive to .umh-versions',
      );
    }

    // Case 5: L != B and R != B and L != R (Conflicting concurrent edits)
    return SyncEvaluationResult(
      relativePath: relativePath,
      conflictCase: 5,
      action: SyncActionType.branchConflict,
      description: 'Concurrent conflicting edits -> Keep both, branch with conflict suffix',
    );
  }

  /// Generates the deterministic branched conflict filename (Case 5)
  String generateConflictPath(String originalPath, DateTime timestamp) {
    final dotIndex = originalPath.lastIndexOf('.');
    final epoch = timestamp.millisecondsSinceEpoch;
    if (dotIndex != -1) {
      final base = originalPath.substring(0, dotIndex);
      final ext = originalPath.substring(dotIndex);
      return '$base.conflict-$deviceId-$epoch$ext';
    }
    return '$originalPath.conflict-$deviceId-$epoch';
  }

  /// Reconciles a folder pair using current file state maps
  Future<List<SyncEvaluationResult>> reconcilePair({
    required String pairId,
    required Map<String, String?> localFiles,  // path -> blake3
    required Map<String, String?> remoteFiles, // path -> blake3
  }) async {
    final pair = _pairs[pairId];
    if (pair == null) throw ArgumentError('Folder pair $pairId not found');

    final journal = _journals[pairId]!;
    final allPaths = <String>{
      ...localFiles.keys,
      ...remoteFiles.keys,
      ...journal.keys,
    };

    final results = <SyncEvaluationResult>[];
    final now = DateTime.now();

    for (final path in allPaths) {
      final baseHash = journal[path]?.baseBlake3;
      final localHash = localFiles[path];
      final remoteHash = remoteFiles[path];

      final eval = evaluate3WaySync(
        relativePath: path,
        baseHash: baseHash,
        localHash: localHash,
        remoteHash: remoteHash,
      );

      results.add(eval);
      _eventController.add(eval);

      // Update journal according to resolution
      switch (eval.action) {
        case SyncActionType.none:
          journal[path] = SyncJournalEntry(
            relativePath: path,
            baseBlake3: localHash,
            localBlake3: localHash,
            remoteBlake3: remoteHash,
            status: SyncFileStatus.inSync,
            lastReconciledAt: now,
          );
          break;
        case SyncActionType.pushLocalToRemote:
          journal[path] = SyncJournalEntry(
            relativePath: path,
            baseBlake3: localHash,
            localBlake3: localHash,
            remoteBlake3: localHash,
            status: SyncFileStatus.pendingPush,
            lastReconciledAt: now,
          );
          break;
        case SyncActionType.pullRemoteToLocal:
          journal[path] = SyncJournalEntry(
            relativePath: path,
            baseBlake3: remoteHash,
            localBlake3: remoteHash,
            remoteBlake3: remoteHash,
            status: SyncFileStatus.pendingPull,
            lastReconciledAt: now,
          );
          break;
        case SyncActionType.updateBaseOnly:
          journal[path] = SyncJournalEntry(
            relativePath: path,
            baseBlake3: localHash,
            localBlake3: localHash,
            remoteBlake3: remoteHash,
            status: SyncFileStatus.reconciled,
            lastReconciledAt: now,
          );
          break;
        case SyncActionType.branchConflict:
          journal[path] = SyncJournalEntry(
            relativePath: path,
            baseBlake3: baseHash,
            localBlake3: localHash,
            remoteBlake3: remoteHash,
            status: SyncFileStatus.conflict,
            lastReconciledAt: now,
          );
          break;
        case SyncActionType.resurrectOrArchive:
          journal[path] = SyncJournalEntry(
            relativePath: path,
            baseBlake3: baseHash,
            localBlake3: localHash,
            remoteBlake3: remoteHash,
            status: SyncFileStatus.conflict,
            lastReconciledAt: now,
          );
          break;
      }
    }

    _pairs[pairId] = pair.copyWith(lastSyncTimestamp: now);
    return results;
  }

  void dispose() {
    _eventController.close();
  }
}
