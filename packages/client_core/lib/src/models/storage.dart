enum StorageLifecycleState {
  active,
  syncing,
  degraded,
  suspended,
  offline,
  readOnlyLocked,
  revoked;

  static StorageLifecycleState fromString(String state) {
    switch (state.toLowerCase().replaceAll('_', '')) {
      case 'active':
        return StorageLifecycleState.active;
      case 'syncing':
        return StorageLifecycleState.syncing;
      case 'degraded':
        return StorageLifecycleState.degraded;
      case 'suspended':
        return StorageLifecycleState.suspended;
      case 'offline':
        return StorageLifecycleState.offline;
      case 'readonlylocked':
      case 'readonly':
        return StorageLifecycleState.readOnlyLocked;
      case 'revoked':
        return StorageLifecycleState.revoked;
      default:
        return StorageLifecycleState.offline;
    }
  }

  String toJson() {
    switch (this) {
      case StorageLifecycleState.active:
        return 'Active';
      case StorageLifecycleState.syncing:
        return 'Syncing';
      case StorageLifecycleState.degraded:
        return 'Degraded';
      case StorageLifecycleState.suspended:
        return 'Suspended';
      case StorageLifecycleState.offline:
        return 'Offline';
      case StorageLifecycleState.readOnlyLocked:
        return 'ReadOnlyLocked';
      case StorageLifecycleState.revoked:
        return 'Revoked';
    }
  }
}

class StorageRoot {
  final String id;
  final String name;
  final String path;
  final StorageLifecycleState state;
  final bool isRemovable;
  final bool isEncrypted;
  final int totalBytes;
  final int usedBytes;
  final int availableBytes;
  final DateTime lastProbedAt;

  const StorageRoot({
    required this.id,
    required this.name,
    required this.path,
    required this.state,
    required this.isRemovable,
    required this.isEncrypted,
    required this.totalBytes,
    required this.usedBytes,
    required this.availableBytes,
    required this.lastProbedAt,
  });

  factory StorageRoot.fromJson(Map<String, dynamic> json) {
    return StorageRoot(
      id: json['id'] as String,
      name: json['name'] as String,
      path: json['path'] as String,
      state: StorageLifecycleState.fromString(json['state'] as String? ?? 'Offline'),
      isRemovable: json['is_removable'] as bool? ?? json['isRemovable'] as bool? ?? false,
      isEncrypted: json['is_encrypted'] as bool? ?? json['isEncrypted'] as bool? ?? false,
      totalBytes: (json['total_bytes'] ?? json['totalBytes'] ?? 0) as int,
      usedBytes: (json['used_bytes'] ?? json['usedBytes'] ?? 0) as int,
      availableBytes: (json['available_bytes'] ?? json['availableBytes'] ?? 0) as int,
      lastProbedAt: json['last_probed_at'] != null
          ? DateTime.parse(json['last_probed_at'] as String)
          : DateTime.now(),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'name': name,
        'path': path,
        'state': state.toJson(),
        'is_removable': isRemovable,
        'is_encrypted': isEncrypted,
        'total_bytes': totalBytes,
        'used_bytes': usedBytes,
        'available_bytes': availableBytes,
        'last_probed_at': lastProbedAt.toIso8601String(),
      };

  double get usedPercentage {
    if (totalBytes <= 0) return 0.0;
    return (usedBytes / totalBytes).clamp(0.0, 1.0);
  }
}

class StorageTelemetry {
  final int totalStorageBytes;
  final int usedStorageBytes;
  final int freeStorageBytes;
  final int activeRootsCount;
  final int offlineRootsCount;

  const StorageTelemetry({
    required this.totalStorageBytes,
    required this.usedStorageBytes,
    required this.freeStorageBytes,
    required this.activeRootsCount,
    required this.offlineRootsCount,
  });

  factory StorageTelemetry.fromJson(Map<String, dynamic> json) {
    return StorageTelemetry(
      totalStorageBytes: (json['total_storage_bytes'] ?? json['totalStorageBytes'] ?? 0) as int,
      usedStorageBytes: (json['used_storage_bytes'] ?? json['usedStorageBytes'] ?? 0) as int,
      freeStorageBytes: (json['free_storage_bytes'] ?? json['freeStorageBytes'] ?? 0) as int,
      activeRootsCount: (json['active_roots_count'] ?? json['activeRootsCount'] ?? 0) as int,
      offlineRootsCount: (json['offline_roots_count'] ?? json['offlineRootsCount'] ?? 0) as int,
    );
  }
}

class RootProbeResult {
  final String rootId;
  final bool isReachable;
  final StorageLifecycleState reportedState;
  final int latencyMs;
  final String? diagnosticMessage;

  const RootProbeResult({
    required this.rootId,
    required this.isReachable,
    required this.reportedState,
    required this.latencyMs,
    this.diagnosticMessage,
  });

  factory RootProbeResult.fromJson(Map<String, dynamic> json) {
    return RootProbeResult(
      rootId: json['root_id'] as String? ?? json['rootId'] as String,
      isReachable: json['is_reachable'] as bool? ?? json['isReachable'] as bool? ?? false,
      reportedState: StorageLifecycleState.fromString(
          json['reported_state'] as String? ?? json['reportedState'] as String? ?? 'Offline'),
      latencyMs: (json['latency_ms'] ?? json['latencyMs'] ?? 0) as int,
      diagnosticMessage: json['diagnostic_message'] as String? ?? json['diagnosticMessage'] as String?,
    );
  }
}
