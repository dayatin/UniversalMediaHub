/// Transport locality tier for distributed media playback replicas.
enum StreamReplicaTier {
  offlineLocalCache(0),
  directLan(1),
  overlayMesh(2),
  directP2p(3),
  blindRelay(4),
  cloudObject(5);

  final int rank;
  const StreamReplicaTier(this.rank);
}

/// Candidate replica serving a logical media item.
class StreamReplicaCandidate {
  final String replicaId;
  final String nodeId;
  final String streamUrl;
  final StreamReplicaTier tier;
  final bool isOnline;
  final int rttMs;
  final bool supportsDirectPlay;
  final String? blake3Hash;

  const StreamReplicaCandidate({
    required this.replicaId,
    required this.nodeId,
    required this.streamUrl,
    required this.tier,
    this.isOnline = true,
    this.rttMs = 50,
    this.supportsDirectPlay = true,
    this.blake3Hash,
  });
}

/// Playback state preserved across automatic multi-source failover.
class PlaybackSessionSnapshot {
  final int positionSeconds;
  final String? audioTrackId;
  final String? subtitleTrackId;
  final int abrTierIndex;

  const PlaybackSessionSnapshot({
    required this.positionSeconds,
    this.audioTrackId,
    this.subtitleTrackId,
    this.abrTierIndex = 0,
  });
}

/// Result of a multi-source failover transition.
class FailoverTransition {
  final StreamReplicaCandidate nextReplica;
  final PlaybackSessionSnapshot preservedSnapshot;
  final int failoverCount;

  const FailoverTransition({
    required this.nextReplica,
    required this.preservedSnapshot,
    required this.failoverCount,
  });
}

/// Ranks online media replicas and fails over mid-session while preserving seek
/// position, selected audio/subtitle tracks, and ABR quality tier.
class MultiSourceFailoverManager {
  final List<StreamReplicaCandidate> _ranked;
  final Set<String> _failedIds = {};
  int _failoverCount = 0;

  MultiSourceFailoverManager(List<StreamReplicaCandidate> candidates)
      : _ranked = rankReplicas(candidates);

  int get failoverCount => _failoverCount;
  List<StreamReplicaCandidate> get rankedReplicas => List.unmodifiable(_ranked);

  static List<StreamReplicaCandidate> rankReplicas(
    List<StreamReplicaCandidate> candidates,
  ) {
    final eligible = candidates.where((c) => c.isOnline).toList();
    eligible.sort((a, b) {
      final tierCmp = a.tier.rank.compareTo(b.tier.rank);
      if (tierCmp != 0) return tierCmp;
      if (a.supportsDirectPlay != b.supportsDirectPlay) {
        return a.supportsDirectPlay ? -1 : 1;
      }
      final rttCmp = a.rttMs.compareTo(b.rttMs);
      if (rttCmp != 0) return rttCmp;
      return a.replicaId.compareTo(b.replicaId);
    });
    return eligible;
  }

  StreamReplicaCandidate? selectPrimary() {
    for (final c in _ranked) {
      if (!_failedIds.contains(c.replicaId)) return c;
    }
    return null;
  }

  /// Marks [failedReplicaId] as dropped and returns the next healthy replica
  /// with the preserved [snapshot], or `null` if all replicas are exhausted.
  FailoverTransition? failover(
    String failedReplicaId,
    PlaybackSessionSnapshot snapshot,
  ) {
    _failedIds.add(failedReplicaId);
    final next = selectPrimary();
    if (next == null) return null;
    _failoverCount++;
    return FailoverTransition(
      nextReplica: next,
      preservedSnapshot: snapshot,
      failoverCount: _failoverCount,
    );
  }
}
