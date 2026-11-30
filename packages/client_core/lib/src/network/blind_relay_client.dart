import 'dart:async';
import 'dart:convert';
import 'package:http/http.dart' as http;

class RelayAdmissionTicket {
  final String ticketId;
  final String hubPublicKey;
  final String clientPublicKey;
  final int expiresAt;
  final String signatureHex;

  const RelayAdmissionTicket({
    required this.ticketId,
    required this.hubPublicKey,
    required this.clientPublicKey,
    required this.expiresAt,
    required this.signatureHex,
  });

  factory RelayAdmissionTicket.fromJson(Map<String, dynamic> json) {
    return RelayAdmissionTicket(
      ticketId: json['ticket_id'] as String? ?? json['ticketId'] as String,
      hubPublicKey: json['hub_public_key'] as String? ?? json['hubPublicKey'] as String,
      clientPublicKey: json['client_public_key'] as String? ?? json['clientPublicKey'] as String,
      expiresAt: (json['expires_at'] ?? json['expiresAt'] ?? 0) as int,
      signatureHex: json['signature_hex'] as String? ?? json['signatureHex'] as String,
    );
  }

  Map<String, dynamic> toJson() => {
        'ticket_id': ticketId,
        'hub_public_key': hubPublicKey,
        'client_public_key': clientPublicKey,
        'expires_at': expiresAt,
        'signature_hex': signatureHex,
      };

  bool get isExpired => (DateTime.now().millisecondsSinceEpoch ~/ 1000) >= expiresAt;
}

class BlindRelaySession {
  final String sessionId;
  final Uri relayEndpoint;
  final RelayAdmissionTicket ticket;
  final DateTime establishedAt;

  const BlindRelaySession({
    required this.sessionId,
    required this.relayEndpoint,
    required this.ticket,
    required this.establishedAt,
  });
}

class BlindRelayClient {
  final Uri relayBaseUri;
  final http.Client _httpClient;

  BlindRelayClient({
    required this.relayBaseUri,
    http.Client? httpClient,
  }) : _httpClient = httpClient ?? http.Client();

  /// Requests a zero-knowledge relay session using the Hub-signed Ed25519 Admission Ticket per ADR-010.
  Future<BlindRelaySession> connectSession({
    required RelayAdmissionTicket ticket,
  }) async {
    if (ticket.isExpired) {
      throw StateError('Cannot establish relay session: ticket has expired');
    }

    final endpoint = relayBaseUri.replace(path: '/api/v1/relay/sessions');
    final response = await _httpClient.post(
      endpoint,
      headers: {'Content-Type': 'application/json', 'Accept': 'application/json'},
      body: jsonEncode({
        'ticket_id': ticket.ticketId,
        'hub_public_key': ticket.hubPublicKey,
        'client_public_key': ticket.clientPublicKey,
        'signature_hex': ticket.signatureHex,
        'expires_at': ticket.expiresAt,
      }),
    );

    if (response.statusCode >= 200 && response.statusCode < 300) {
      final json = jsonDecode(response.body) as Map<String, dynamic>;
      final sessionId = (json['session_id'] ?? json['sessionId']) as String;
      final sessionUrl = (json['session_url'] ?? json['sessionUrl']) as String? ??
          relayBaseUri.replace(path: '/api/v1/relay/tunnel/$sessionId').toString();

      return BlindRelaySession(
        sessionId: sessionId,
        relayEndpoint: Uri.parse(sessionUrl),
        ticket: ticket,
        establishedAt: DateTime.now(),
      );
    }

    throw StateError('Relay admission rejected with status ${response.statusCode}: ${response.body}');
  }
}
