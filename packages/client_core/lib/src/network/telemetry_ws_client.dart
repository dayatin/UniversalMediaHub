import 'dart:async';
import 'dart:convert';
import 'dart:io';

class TelemetryEvent {
  final String topic;
  final String eventType;
  final dynamic payload;
  final DateTime receivedAt;

  const TelemetryEvent({
    required this.topic,
    required this.eventType,
    this.payload,
    required this.receivedAt,
  });

  factory TelemetryEvent.fromJson(Map<String, dynamic> json) {
    return TelemetryEvent(
      topic: json['topic'] as String? ?? 'general',
      eventType: json['event_type'] as String? ?? json['type'] as String? ?? 'message',
      payload: json['payload'] ?? json['data'],
      receivedAt: DateTime.now(),
    );
  }
}

class TelemetryWsClient {
  final Uri baseWsUri;
  String? _accessToken;
  WebSocket? _socket;
  Timer? _reconnectTimer;
  Timer? _pingTimer;
  bool _isDisposed = false;
  int _reconnectAttempts = 0;

  final Set<String> _subscribedTopics = {};
  final StreamController<TelemetryEvent> _eventController = StreamController<TelemetryEvent>.broadcast();

  void Function()? onRevocationReceived;

  TelemetryWsClient({
    required this.baseWsUri,
    this._accessToken,
    this.onRevocationReceived,
  });

  Stream<TelemetryEvent> get events => _eventController.stream;
  bool get isConnected => _socket != null && _socket!.readyState == WebSocket.open;

  void updateToken(String? token) {
    _accessToken = token;
    if (isConnected) {
      _sendAuthenticate();
    }
  }

  Future<void> connect() async {
    if (_isDisposed) return;

    var wsUrl = baseWsUri.replace(path: '/api/v1/ws');
    if (_accessToken != null && _accessToken!.isNotEmpty) {
      wsUrl = wsUrl.replace(
        queryParameters: {...wsUrl.queryParameters, 'token': _accessToken!},
      );
    }

    try {
      _socket = await WebSocket.connect(wsUrl.toString()).timeout(const Duration(seconds: 4));
      _reconnectAttempts = 0;

      _socket!.listen(
        _onMessage,
        onError: _onError,
        onDone: _onDone,
        cancelOnError: false,
      );

      _sendAuthenticate();
      _resubscribeAll();
      _startPingTimer();
    } catch (_) {
      _scheduleReconnect();
    }
  }

  void subscribe(String topic) {
    _subscribedTopics.add(topic);
    if (isConnected) {
      _sendFrame('Subscribe', {'topic': topic});
    }
  }

  void unsubscribe(String topic) {
    _subscribedTopics.remove(topic);
    if (isConnected) {
      _sendFrame('Unsubscribe', {'topic': topic});
    }
  }

  void _sendAuthenticate() {
    if (_accessToken != null && isConnected) {
      _sendFrame('Authenticate', {'token': _accessToken});
    }
  }

  void _resubscribeAll() {
    for (final topic in _subscribedTopics) {
      _sendFrame('Subscribe', {'topic': topic});
    }
  }

  void _sendFrame(String action, Map<String, dynamic> data) {
    if (isConnected) {
      try {
        _socket!.add(jsonEncode({'action': action, ...data}));
      } catch (_) {}
    }
  }

  void _onMessage(dynamic data) {
    if (data is String) {
      try {
        final json = jsonDecode(data);
        if (json is Map<String, dynamic>) {
          final event = TelemetryEvent.fromJson(json);
          _eventController.add(event);

          if (event.topic == 'auth:revocation' || event.eventType == 'Revocation') {
            onRevocationReceived?.call();
            disconnect();
          }
        }
      } catch (_) {}
    }
  }

  void _onError(dynamic error) {
    _cleanupSocket();
    _scheduleReconnect();
  }

  void _onDone() {
    _cleanupSocket();
    _scheduleReconnect();
  }

  void _cleanupSocket() {
    _pingTimer?.cancel();
    _socket?.close();
    _socket = null;
  }

  void _startPingTimer() {
    _pingTimer?.cancel();
    _pingTimer = Timer.periodic(const Duration(seconds: 30), (_) {
      if (isConnected) {
        _sendFrame('Ping', {'timestamp': DateTime.now().millisecondsSinceEpoch});
      }
    });
  }

  void _scheduleReconnect() {
    if (_isDisposed) return;
    _reconnectTimer?.cancel();
    final delaySeconds = (1 << _reconnectAttempts.clamp(0, 5)); // 1, 2, 4, 8, 16, 32s
    _reconnectAttempts++;
    _reconnectTimer = Timer(Duration(seconds: delaySeconds), () {
      connect();
    });
  }

  void disconnect() {
    _reconnectTimer?.cancel();
    _pingTimer?.cancel();
    _cleanupSocket();
  }

  void dispose() {
    _isDisposed = true;
    disconnect();
    _eventController.close();
  }
}
