enum DeviceRole {
  mediaConsumer,
  storageNode,
  edgeRelay,
  adminClient;

  static DeviceRole fromString(String role) {
    switch (role.toLowerCase()) {
      case 'mediaconsumer':
        return DeviceRole.mediaConsumer;
      case 'storagenode':
        return DeviceRole.storageNode;
      case 'edgerelay':
        return DeviceRole.edgeRelay;
      case 'adminclient':
        return DeviceRole.adminClient;
      default:
        return DeviceRole.mediaConsumer;
    }
  }

  String toJson() {
    switch (this) {
      case DeviceRole.mediaConsumer:
        return 'MediaConsumer';
      case DeviceRole.storageNode:
        return 'StorageNode';
      case DeviceRole.edgeRelay:
        return 'EdgeRelay';
      case DeviceRole.adminClient:
        return 'AdminClient';
    }
  }
}

class PairingChallenge {
  final String challengeId;
  final String qrUri;
  final String shortCode;
  final String deviceFingerprint;
  final int expiresInSeconds;
  final DateTime createdAt;

  const PairingChallenge({
    required this.challengeId,
    required this.qrUri,
    required this.shortCode,
    required this.deviceFingerprint,
    required this.expiresInSeconds,
    required this.createdAt,
  });

  factory PairingChallenge.fromJson(Map<String, dynamic> json) {
    return PairingChallenge(
      challengeId: json['challenge_id'] as String? ?? json['challengeId'] as String,
      qrUri: json['qr_uri'] as String? ?? json['qrUri'] as String,
      shortCode: json['short_code'] as String? ?? json['shortCode'] as String,
      deviceFingerprint: json['device_fingerprint'] as String? ?? json['deviceFingerprint'] as String,
      expiresInSeconds: (json['expires_in_seconds'] ?? json['expiresInSeconds'] ?? 300) as int,
      createdAt: json['created_at'] != null
          ? DateTime.parse(json['created_at'] as String)
          : DateTime.now(),
    );
  }
}

class EnrolledDevice {
  final String id;
  final String deviceName;
  final DeviceRole role;
  final String clientPlatform;
  final String clientVersion;
  final DateTime enrolledAt;
  final DateTime lastSeenAt;

  const EnrolledDevice({
    required this.id,
    required this.deviceName,
    required this.role,
    required this.clientPlatform,
    required this.clientVersion,
    required this.enrolledAt,
    required this.lastSeenAt,
  });

  factory EnrolledDevice.fromJson(Map<String, dynamic> json) {
    return EnrolledDevice(
      id: json['id'] as String,
      deviceName: json['device_name'] as String? ?? json['deviceName'] as String? ?? 'Device',
      role: DeviceRole.fromString(json['role'] as String? ?? 'MediaConsumer'),
      clientPlatform: json['client_platform'] as String? ?? json['clientPlatform'] as String? ?? 'Flutter',
      clientVersion: json['client_version'] as String? ?? json['clientVersion'] as String? ?? '1.0.0',
      enrolledAt: json['enrolled_at'] != null
          ? DateTime.parse(json['enrolled_at'] as String)
          : DateTime.now(),
      lastSeenAt: json['last_seen_at'] != null
          ? DateTime.parse(json['last_seen_at'] as String)
          : DateTime.now(),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'device_name': deviceName,
        'role': role.toJson(),
        'client_platform': clientPlatform,
        'client_version': clientVersion,
        'enrolled_at': enrolledAt.toIso8601String(),
        'last_seen_at': lastSeenAt.toIso8601String(),
      };
}
