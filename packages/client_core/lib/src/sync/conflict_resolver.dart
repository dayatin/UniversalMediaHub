
enum ConflictChoice {
  keepLocal,
  keepRemote,
  keepBoth,
  customBranch,
}

class ConflictItem {
  final String relativePath;
  final int localSizeBytes;
  final DateTime localModifiedAt;
  final String localHash;
  final int remoteSizeBytes;
  final DateTime remoteModifiedAt;
  final String remoteHash;
  final int conflictCase; // 5 or 6

  const ConflictItem({
    required this.relativePath,
    required this.localSizeBytes,
    required this.localModifiedAt,
    required this.localHash,
    required this.remoteSizeBytes,
    required this.remoteModifiedAt,
    required this.remoteHash,
    required this.conflictCase,
  });
}

class ConflictResolutionDecision {
  final String relativePath;
  final ConflictChoice choice;
  final String? customBranchPath;
  final String description;

  const ConflictResolutionDecision({
    required this.relativePath,
    required this.choice,
    this.customBranchPath,
    required this.description,
  });
}

class ConflictResolver {
  final String deviceId;

  const ConflictResolver({required this.deviceId});

  ConflictResolutionDecision resolve({
    required ConflictItem item,
    required ConflictChoice choice,
    String? customBranchName,
  }) {
    switch (choice) {
      case ConflictChoice.keepLocal:
        return ConflictResolutionDecision(
          relativePath: item.relativePath,
          choice: choice,
          description: 'Keep local version (${item.localSizeBytes} B) and overwrite remote',
        );

      case ConflictChoice.keepRemote:
        return ConflictResolutionDecision(
          relativePath: item.relativePath,
          choice: choice,
          description: 'Keep remote version (${item.remoteSizeBytes} B) and overwrite local',
        );

      case ConflictChoice.keepBoth:
        final timestamp = DateTime.now();
        final branchPath = _computeBranchPath(item.relativePath, timestamp);
        return ConflictResolutionDecision(
          relativePath: item.relativePath,
          choice: choice,
          customBranchPath: branchPath,
          description: 'Preserve local and save remote to branched path: $branchPath',
        );

      case ConflictChoice.customBranch:
        final branchPath = customBranchName ?? _computeBranchPath(item.relativePath, DateTime.now());
        return ConflictResolutionDecision(
          relativePath: item.relativePath,
          choice: choice,
          customBranchPath: branchPath,
          description: 'Save conflicting version to custom path: $branchPath',
        );
    }
  }

  List<ConflictResolutionDecision> resolveAll({
    required List<ConflictItem> items,
    required ConflictChoice choice,
  }) {
    return items.map((item) => resolve(item: item, choice: choice)).toList();
  }

  String _computeBranchPath(String originalPath, DateTime timestamp) {
    final dotIndex = originalPath.lastIndexOf('.');
    final epoch = timestamp.millisecondsSinceEpoch;
    if (dotIndex != -1) {
      final base = originalPath.substring(0, dotIndex);
      final ext = originalPath.substring(dotIndex);
      return '$base.conflict-$deviceId-$epoch$ext';
    }
    return '$originalPath.conflict-$deviceId-$epoch';
  }
}
