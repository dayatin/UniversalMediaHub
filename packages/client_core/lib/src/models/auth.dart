import 'dart:convert';

enum AccountRole {
  superAdmin,
  admin,
  standard,
  restricted,
  guest;

  static AccountRole fromString(String role) {
    switch (role.toLowerCase()) {
      case 'superadmin':
        return AccountRole.superAdmin;
      case 'admin':
        return AccountRole.admin;
      case 'standard':
        return AccountRole.standard;
      case 'restricted':
        return AccountRole.restricted;
      case 'guest':
        return AccountRole.guest;
      default:
        return AccountRole.standard;
    }
  }

  String toJson() {
    switch (this) {
      case AccountRole.superAdmin:
        return 'SuperAdmin';
      case AccountRole.admin:
        return 'Admin';
      case AccountRole.standard:
        return 'Standard';
      case AccountRole.restricted:
        return 'Restricted';
      case AccountRole.guest:
        return 'Guest';
    }
  }
}

class Profile {
  final String id;
  final String accountId;
  final String name;
  final String? avatarUrl;
  final bool isKids;
  final int maxAgeRating;
  final bool hasPin;
  final DateTime createdAt;

  const Profile({
    required this.id,
    required this.accountId,
    required this.name,
    this.avatarUrl,
    required this.isKids,
    required this.maxAgeRating,
    required this.hasPin,
    required this.createdAt,
  });

  factory Profile.fromJson(Map<String, dynamic> json) {
    return Profile(
      id: json['id'] as String,
      accountId: json['account_id'] as String? ?? json['accountId'] as String? ?? '',
      name: json['name'] as String,
      avatarUrl: json['avatar_url'] as String? ?? json['avatarUrl'] as String?,
      isKids: json['is_kids'] as bool? ?? json['isKids'] as bool? ?? false,
      maxAgeRating: json['max_age_rating'] as int? ?? json['maxAgeRating'] as int? ?? 18,
      hasPin: json['has_pin'] as bool? ?? json['hasPin'] as bool? ?? false,
      createdAt: json['created_at'] != null
          ? DateTime.parse(json['created_at'] as String)
          : (json['createdAt'] != null
              ? DateTime.parse(json['createdAt'] as String)
              : DateTime.now()),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'account_id': accountId,
        'name': name,
        'avatar_url': avatarUrl,
        'is_kids': isKids,
        'max_age_rating': maxAgeRating,
        'has_pin': hasPin,
        'created_at': createdAt.toIso8601String(),
      };
}

class Account {
  final String id;
  final String username;
  final AccountRole role;
  final List<Profile> profiles;
  final DateTime createdAt;

  const Account({
    required this.id,
    required this.username,
    required this.role,
    required this.profiles,
    required this.createdAt,
  });

  factory Account.fromJson(Map<String, dynamic> json) {
    final rawProfiles = json['profiles'] as List<dynamic>? ?? [];
    return Account(
      id: json['id'] as String,
      username: json['username'] as String,
      role: AccountRole.fromString(json['role'] as String? ?? 'Standard'),
      profiles: rawProfiles
          .map((p) => Profile.fromJson(p as Map<String, dynamic>))
          .toList(),
      createdAt: json['created_at'] != null
          ? DateTime.parse(json['created_at'] as String)
          : DateTime.now(),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'username': username,
        'role': role.toJson(),
        'profiles': profiles.map((p) => p.toJson()).toList(),
        'created_at': createdAt.toIso8601String(),
      };
}

class TokenPair {
  final String accessToken;
  final String refreshToken;
  final int expiresIn;
  final String tokenType;

  const TokenPair({
    required this.accessToken,
    required this.refreshToken,
    required this.expiresIn,
    this.tokenType = 'Bearer',
  });

  factory TokenPair.fromJson(Map<String, dynamic> json) {
    return TokenPair(
      accessToken: json['access_token'] as String? ?? json['accessToken'] as String,
      refreshToken: json['refresh_token'] as String? ?? json['refreshToken'] as String,
      expiresIn: json['expires_in'] as int? ?? json['expiresIn'] as int? ?? 900,
      tokenType: json['token_type'] as String? ?? json['tokenType'] as String? ?? 'Bearer',
    );
  }

  Map<String, dynamic> toJson() => {
        'access_token': accessToken,
        'refresh_token': refreshToken,
        'expires_in': expiresIn,
        'token_type': tokenType,
      };
}

class SessionClaims {
  final String sub;
  final String accountId;
  final String profileId;
  final String role;
  final String deviceId;
  final int exp;

  const SessionClaims({
    required this.sub,
    required this.accountId,
    required this.profileId,
    required this.role,
    required this.deviceId,
    required this.exp,
  });

  factory SessionClaims.fromJwt(String token) {
    final parts = token.split('.');
    if (parts.length != 3) {
      throw FormatException('Invalid JWT token structure');
    }
    final normalized = base64Url.normalize(parts[1]);
    final payload = utf8.decode(base64Url.decode(normalized));
    final json = jsonDecode(payload) as Map<String, dynamic>;
    return SessionClaims(
      sub: json['sub'] as String? ?? '',
      accountId: json['account_id'] as String? ?? json['accountId'] as String? ?? '',
      profileId: json['profile_id'] as String? ?? json['profileId'] as String? ?? '',
      role: json['role'] as String? ?? 'Standard',
      deviceId: json['device_id'] as String? ?? json['deviceId'] as String? ?? '',
      exp: json['exp'] as int? ?? 0,
    );
  }

  bool get isExpired {
    final nowSeconds = DateTime.now().millisecondsSinceEpoch ~/ 1000;
    return nowSeconds >= exp;
  }
}

class BootstrapStatus {
  final bool isBootstrapped;
  final String? serverId;
  final String version;

  const BootstrapStatus({
    required this.isBootstrapped,
    this.serverId,
    required this.version,
  });

  factory BootstrapStatus.fromJson(Map<String, dynamic> json) {
    return BootstrapStatus(
      isBootstrapped: json['is_bootstrapped'] as bool? ?? json['isBootstrapped'] as bool? ?? false,
      serverId: json['server_id'] as String? ?? json['serverId'] as String?,
      version: json['version'] as String? ?? '0.1.0',
    );
  }
}
