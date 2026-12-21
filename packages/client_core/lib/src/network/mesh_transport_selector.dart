import 'dart:async';

/// 4-tier Universal Device Mesh transport priority matching Rust `MeshTransportKind` (`FR-CONN-001`).
enum MeshTransportTier {
  directLan(priority: 1, wireName: 'direct_lan', label: 'Direct LAN'),
  overlay(priority: 2, wireName: 'overlay', label: 'Overlay (Tailscale/WireGuard)'),
  webrtcP2p(priority: 3, wireName: 'webrtc_p2p', label: 'WebRTC P2P (ICE/STUN/TURN)'),
  blindRelay(priority: 4, wireName: 'blind_relay', label: 'Self-Hosted Blind Relay (E2EE)');

  final int priority;
  final String wireName;
  final String label;

  const MeshTransportTier({
    required this.priority,
    required this.wireName,
    required this.label,
  });
}

/// Network roaming event triggering transport re-evaluation (`FR-CONN-003`).
enum MeshRoamingEvent {
  interfaceChanged,
  wifiToCellular,
  cellularToWifi,
  vpnToggled,
  manualReprobe,
}

/// Candidate endpoint evaluated by [MeshTransportSelector].
class MeshTransportCandidate {
  final MeshTransportTier tier;
  final Uri endpoint;
  final String label;

  const MeshTransportCandidate({
    required this.tier,
    required this.endpoint,
    required this.label,
  });
}

/// Probe result for a single [MeshTransportCandidate].
class MeshProbeOutcome {
  final MeshTransportCandidate candidate;
  final bool reachable;
  final int? rttMs;
  final String? error;

  const MeshProbeOutcome({
    required this.candidate,
    required this.reachable,
    this.rttMs,
    this.error,
  });
}

/// Structured connectivity diagnostics snapshot matching `/api/v1/network/diagnostics`.
class MeshTransportDiagnostics {
  final MeshTransportTier? activeTier;
  final Uri? activeEndpoint;
  final int? activeRttMs;
  final bool fallbackUsed;
  final String? fallbackReason;
  final List<MeshProbeOutcome> probes;

  const MeshTransportDiagnostics({
    required this.activeTier,
    required this.activeEndpoint,
    required this.activeRttMs,
    required this.fallbackUsed,
    required this.fallbackReason,
    required this.probes,
  });
}

/// Roaming transition telemetry returned by [MeshTransportSelector.handleRoaming].
class MeshRoamingReport {
  final MeshRoamingEvent event;
  final MeshTransportTier? previousTier;
  final MeshTransportTier? newTier;
  final bool promoted;
  final bool degraded;
  final MeshTransportDiagnostics diagnostics;

  const MeshRoamingReport({
    required this.event,
    required this.previousTier,
    required this.newTier,
    required this.promoted,
    required this.degraded,
    required this.diagnostics,
  });
}

/// Function signature for probing a single candidate and returning RTT in milliseconds (`null` if unreachable).
typedef MeshCandidateProbeFn = Future<int?> Function(MeshTransportCandidate candidate);

/// Classifies an endpoint [Uri] into its expected [MeshTransportTier], matching Rust `classify_endpoint_kind`.
MeshTransportTier classifyMeshEndpointTier(Uri uri) {
  final scheme = uri.scheme.toLowerCase();
  if (scheme == 'webrtc') return MeshTransportTier.webrtcP2p;
  if (scheme == 'relay' || uri.host.toLowerCase().contains('umh-relay')) {
    return MeshTransportTier.blindRelay;
  }

  final host = uri.host.toLowerCase();
  if (host.endsWith('.ts.net') ||
      host.endsWith('.tailscale.net') ||
      host.endsWith('.wg.local')) {
    return MeshTransportTier.overlay;
  }

  if (host == 'localhost' ||
      host == '127.0.0.1' ||
      host == '::1' ||
      host.endsWith('.local') ||
      host.endsWith('.lan')) {
    return MeshTransportTier.directLan;
  }

  final parts = host.split('.');
  if (parts.length == 4) {
    final octets = parts.map(int.tryParse).toList();
    if (octets.every((o) => o != null && o >= 0 && o <= 255)) {
      final a = octets[0]!;
      final b = octets[1]!;
      // RFC 6598 100.64.0.0/10 (Tailscale / Headscale overlay CGNAT range)
      if (a == 100 && b >= 64 && b <= 127) {
        return MeshTransportTier.overlay;
      }
      // RFC 1918 / Link-local LAN
      if (a == 10 ||
          (a == 172 && b >= 16 && b <= 31) ||
          (a == 192 && b == 168) ||
          (a == 169 && b == 254)) {
        return MeshTransportTier.directLan;
      }
      return MeshTransportTier.blindRelay;
    }
  }

  return MeshTransportTier.overlay;
}

/// Cross-platform 4-tier transport selector with roaming promotion/degradation tracking.
class MeshTransportSelector {
  final MeshCandidateProbeFn probeFn;
  MeshTransportDiagnostics? _lastDiagnostics;

  MeshTransportSelector({required this.probeFn});

  MeshTransportDiagnostics? get lastDiagnostics => _lastDiagnostics;

  /// Probes all [candidates] concurrently and selects the highest-priority reachable tier
  /// (`directLan` -> `overlay` -> `webrtcP2p` -> `blindRelay`), breaking ties by lowest RTT.
  Future<MeshTransportDiagnostics> selectBest(
    List<MeshTransportCandidate> candidates,
  ) async {
    final outcomes = await Future.wait(
      candidates.map((c) async {
        try {
          final rtt = await probeFn(c);
          if (rtt != null && rtt >= 0) {
            return MeshProbeOutcome(candidate: c, reachable: true, rttMs: rtt);
          }
          return MeshProbeOutcome(
            candidate: c,
            reachable: false,
            error: 'unreachable',
          );
        } catch (e) {
          return MeshProbeOutcome(
            candidate: c,
            reachable: false,
            error: e.toString(),
          );
        }
      }),
    );

    outcomes.sort((a, b) {
      final tierCmp = a.candidate.tier.priority.compareTo(b.candidate.tier.priority);
      if (tierCmp != 0) return tierCmp;
      final aRtt = a.rttMs ?? 0x7fffffff;
      final bRtt = b.rttMs ?? 0x7fffffff;
      return aRtt.compareTo(bRtt);
    });

    MeshProbeOutcome? winner;
    for (final o in outcomes) {
      if (o.reachable) {
        winner = o;
        break;
      }
    }

    final fallbackUsed = winner?.candidate.tier == MeshTransportTier.blindRelay;
    String? fallbackReason;
    if (winner == null) {
      fallbackReason = 'All transport candidates unreachable';
    } else if (fallbackUsed) {
      final failedHigher = outcomes
          .where((o) => !o.reachable && o.candidate.tier.priority < MeshTransportTier.blindRelay.priority)
          .map((o) => '${o.candidate.tier.label}: ${o.error ?? 'unreachable'}')
          .toList();
      fallbackReason = failedHigher.isEmpty
          ? 'Only BlindRelay candidate supplied'
          : failedHigher.join('; ');
    }

    final diag = MeshTransportDiagnostics(
      activeTier: winner?.candidate.tier,
      activeEndpoint: winner?.candidate.endpoint,
      activeRttMs: winner?.rttMs,
      fallbackUsed: fallbackUsed,
      fallbackReason: fallbackReason,
      probes: outcomes,
    );
    _lastDiagnostics = diag;
    return diag;
  }

  /// Re-evaluates candidates after a network roaming event and reports tier promotion/degradation.
  Future<MeshRoamingReport> handleRoaming(
    MeshRoamingEvent event,
    List<MeshTransportCandidate> candidates,
  ) async {
    final prev = _lastDiagnostics?.activeTier;
    final diag = await selectBest(candidates);
    final next = diag.activeTier;
    final promoted = prev != null && next != null && next.priority < prev.priority;
    final degraded = prev != null && next != null && next.priority > prev.priority;
    return MeshRoamingReport(
      event: event,
      previousTier: prev,
      newTier: next,
      promoted: promoted,
      degraded: degraded,
      diagnostics: diag,
    );
  }
}
