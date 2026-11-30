enum ConnectionTier {
  directLan(priority: 1, label: 'Direct LAN'),
  directRemote(priority: 2, label: 'Direct Remote (WAN)'),
  meshOverlay(priority: 3, label: 'Encrypted Mesh Overlay'),
  blindRelay(priority: 4, label: 'Self-Hosted Blind Relay');

  final int priority;
  final String label;

  const ConnectionTier({required this.priority, required this.label});
}

class ConnectionCandidate {
  final ConnectionTier tier;
  final Uri uri;
  final int latencyMs;
  final bool isReachable;

  const ConnectionCandidate({
    required this.tier,
    required this.uri,
    this.latencyMs = -1,
    this.isReachable = false,
  });

  ConnectionCandidate copyWith({
    int? latencyMs,
    bool? isReachable,
  }) {
    return ConnectionCandidate(
      tier: tier,
      uri: uri,
      latencyMs: latencyMs ?? this.latencyMs,
      isReachable: isReachable ?? this.isReachable,
    );
  }

  @override
  String toString() =>
      'ConnectionCandidate(tier: ${tier.label}, uri: $uri, latency: ${latencyMs}ms, reachable: $isReachable)';
}
