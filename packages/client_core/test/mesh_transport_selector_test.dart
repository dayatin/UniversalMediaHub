import 'package:client_core/client_core.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('MeshTransportSelector 4-tier parity & roaming', () {
    test('classifyMeshEndpointTier matches Rust classify_endpoint_kind', () {
      expect(
        classifyMeshEndpointTier(Uri.parse('http://192.168.0.111:8080')),
        MeshTransportTier.directLan,
      );
      expect(
        classifyMeshEndpointTier(Uri.parse('https://daya.tail393c57.ts.net')),
        MeshTransportTier.overlay,
      );
      expect(
        classifyMeshEndpointTier(Uri.parse('http://100.114.101.2:8080')),
        MeshTransportTier.overlay,
      );
      expect(
        classifyMeshEndpointTier(Uri.parse('webrtc://peer_node_1')),
        MeshTransportTier.webrtcP2p,
      );
      expect(
        classifyMeshEndpointTier(Uri.parse('relay://relay.example.com:8443')),
        MeshTransportTier.blindRelay,
      );
    });

    test('prioritizes directLan > overlay > webrtcP2p > blindRelay and tracks roaming promotion', () async {
      var lanOnline = false;
      final selector = MeshTransportSelector(
        probeFn: (candidate) async {
          switch (candidate.tier) {
            case MeshTransportTier.directLan:
              return lanOnline ? 8 : null;
            case MeshTransportTier.overlay:
              return null;
            case MeshTransportTier.webrtcP2p:
              return null;
            case MeshTransportTier.blindRelay:
              return 42;
          }
        },
      );

      final candidates = [
        MeshTransportCandidate(
          tier: MeshTransportTier.directLan,
          endpoint: Uri.parse('http://192.168.0.111:8080'),
          label: 'LAN',
        ),
        MeshTransportCandidate(
          tier: MeshTransportTier.overlay,
          endpoint: Uri.parse('https://daya.tail393c57.ts.net'),
          label: 'Tailscale',
        ),
        MeshTransportCandidate(
          tier: MeshTransportTier.blindRelay,
          endpoint: Uri.parse('relay://relay.example.com:8443'),
          label: 'Relay',
        ),
      ];

      // Initially on cellular: falls back to blindRelay with reason
      final first = await selector.selectBest(candidates);
      expect(first.activeTier, MeshTransportTier.blindRelay);
      expect(first.fallbackUsed, isTrue);
      expect(first.fallbackReason, contains('Direct LAN'));

      // Roam to Wi-Fi: LAN comes online -> promoted to directLan
      lanOnline = true;
      final roam = await selector.handleRoaming(
        MeshRoamingEvent.cellularToWifi,
        candidates,
      );
      expect(roam.previousTier, MeshTransportTier.blindRelay);
      expect(roam.newTier, MeshTransportTier.directLan);
      expect(roam.promoted, isTrue);
      expect(roam.degraded, isFalse);
      expect(roam.diagnostics.fallbackUsed, isFalse);
    });
  });
}
