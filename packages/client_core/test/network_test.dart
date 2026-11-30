import 'dart:convert';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:client_core/client_core.dart';

void main() {
  group('ConnectionCandidate & ConnectionTier', () {
    test('ConnectionTier priorities strictly enforce LAN > Remote > Mesh > Relay', () {
      expect(ConnectionTier.directLan.priority, lessThan(ConnectionTier.directRemote.priority));
      expect(ConnectionTier.directRemote.priority, lessThan(ConnectionTier.meshOverlay.priority));
      expect(ConnectionTier.meshOverlay.priority, lessThan(ConnectionTier.blindRelay.priority));
    });

    test('ConnectionCandidate copyWith updates latency and reachability', () {
      final candidate = ConnectionCandidate(
        tier: ConnectionTier.directLan,
        uri: Uri.parse('http://192.168.1.100:8080'),
      );
      expect(candidate.isReachable, isFalse);
      expect(candidate.latencyMs, equals(-1));

      final updated = candidate.copyWith(isReachable: true, latencyMs: 12);
      expect(updated.isReachable, isTrue);
      expect(updated.latencyMs, equals(12));
    });
  });

  group('HappyEyeballsProber', () {
    test('Prober selects fastest highest-priority tier (Direct LAN over Relay)', () async {
      final mockClient = MockClient((request) async {
        if (request.url.host == '192.168.1.50') {
          return http.Response('{"status":"ok"}', 200);
        } else if (request.url.host == 'relay.example.com') {
          return http.Response('{"status":"ok"}', 200);
        }
        return http.Response('Not Found', 404);
      });

      final prober = HappyEyeballsProber(httpClient: mockClient);

      final lanCandidate = ConnectionCandidate(
        tier: ConnectionTier.directLan,
        uri: Uri.parse('http://192.168.1.50:8080'),
      );
      final relayCandidate = ConnectionCandidate(
        tier: ConnectionTier.blindRelay,
        uri: Uri.parse('https://relay.example.com'),
      );

      final best = await prober.selectBestCandidate([relayCandidate, lanCandidate]);
      expect(best, isNotNull);
      expect(best!.tier, equals(ConnectionTier.directLan));
      expect(best.isReachable, isTrue);
    });

    test('Prober promotes to LAN when LAN becomes reachable in background', () async {
      int probeCount = 0;
      final mockClient = MockClient((request) async {
        probeCount++;
        // LAN is only reachable on probe 2 onwards
        if (probeCount > 1 && request.url.host == '192.168.1.50') {
          return http.Response('{"status":"ok"}', 200);
        }
        return http.Response('Error', 500);
      });

      final prober = HappyEyeballsProber(httpClient: mockClient);

      final lanCandidate = ConnectionCandidate(
        tier: ConnectionTier.directLan,
        uri: Uri.parse('http://192.168.1.50:8080'),
      );

      ConnectionCandidate? promotedCandidate;
      prober.startLanPromotionWatcher(
        lanCandidates: [lanCandidate],
        onPromoted: (candidate) {
          promotedCandidate = candidate;
        },
        interval: const Duration(milliseconds: 50),
      );

      await Future.delayed(const Duration(milliseconds: 160));
      prober.stopLanPromotionWatcher();

      expect(promotedCandidate, isNotNull);
      expect(promotedCandidate!.tier, equals(ConnectionTier.directLan));
      expect(promotedCandidate!.isReachable, isTrue);
    });
  });

  group('BlindRelayClient', () {
    test('Admission ticket serialization and expiry check', () {
      final nowSec = DateTime.now().millisecondsSinceEpoch ~/ 1000;
      final validTicket = RelayAdmissionTicket(
        ticketId: 't-123',
        hubPublicKey: 'hub-pub-key-hex',
        clientPublicKey: 'client-pub-key-hex',
        expiresAt: nowSec + 3600,
        signatureHex: 'sig-hex',
      );
      expect(validTicket.isExpired, isFalse);

      final expiredTicket = RelayAdmissionTicket(
        ticketId: 't-old',
        hubPublicKey: 'hub-pub-key-hex',
        clientPublicKey: 'client-pub-key-hex',
        expiresAt: nowSec - 10,
        signatureHex: 'sig-hex',
      );
      expect(expiredTicket.isExpired, isTrue);
    });

    test('Connects relay session successfully with valid ticket', () async {
      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/relay/sessions') {
          return http.Response(
            jsonEncode({
              'session_id': 'sess-relay-999',
              'session_url': 'https://relay.example.com/api/v1/relay/tunnel/sess-relay-999',
            }),
            200,
          );
        }
        return http.Response('Not Found', 404);
      });

      final relayClient = BlindRelayClient(
        relayBaseUri: Uri.parse('https://relay.example.com'),
        httpClient: mockClient,
      );

      final ticket = RelayAdmissionTicket(
        ticketId: 't-123',
        hubPublicKey: 'hub-pub-key-hex',
        clientPublicKey: 'client-pub-key-hex',
        expiresAt: (DateTime.now().millisecondsSinceEpoch ~/ 1000) + 3600,
        signatureHex: 'sig-hex',
      );

      final session = await relayClient.connectSession(ticket: ticket);
      expect(session.sessionId, equals('sess-relay-999'));
      expect(session.relayEndpoint.path, contains('sess-relay-999'));
    });
  });

  group('TelemetryEvent', () {
    test('Parses storage and revocation events correctly', () {
      final eventJson = {
        'topic': 'storage:roots',
        'event_type': 'RootStateChanged',
        'payload': {'root_id': 'root-1', 'state': 'Active'},
      };

      final event = TelemetryEvent.fromJson(eventJson);
      expect(event.topic, equals('storage:roots'));
      expect(event.eventType, equals('RootStateChanged'));
      expect(event.payload['root_id'], equals('root-1'));
    });
  });
}
