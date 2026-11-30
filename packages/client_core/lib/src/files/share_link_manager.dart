import 'dart:math';
import 'package:crypto/crypto.dart';
import '../api/api_client.dart';

enum ShareScope {
  readOnly,
  uploadDropboxOnly,
}

class ShareLinkConfig {
  final String rootId;
  final String path;
  final ShareScope scope;
  final int expiresInDays;
  final int? maxDownloadCount;
  final String? password;

  const ShareLinkConfig({
    required this.rootId,
    required this.path,
    this.scope = ShareScope.readOnly,
    this.expiresInDays = 7,
    this.maxDownloadCount,
    this.password,
  });
}

class ShareLinkItem {
  final String shareId;
  final String secretToken;
  final String shareUrl;
  final String rootId;
  final String path;
  final ShareScope scope;
  final DateTime expiresAt;
  final int? maxDownloadCount;
  final int currentDownloadCount;
  final bool hasPassword;
  final bool isRevoked;
  final DateTime createdAt;

  const ShareLinkItem({
    required this.shareId,
    required this.secretToken,
    required this.shareUrl,
    required this.rootId,
    required this.path,
    required this.scope,
    required this.expiresAt,
    this.maxDownloadCount,
    this.currentDownloadCount = 0,
    required this.hasPassword,
    this.isRevoked = false,
    required this.createdAt,
  });

  bool get isExpired => DateTime.now().isAfter(expiresAt);
  bool get isExhausted =>
      maxDownloadCount != null && currentDownloadCount >= maxDownloadCount!;
  bool get isValid => !isRevoked && !isExpired && !isExhausted;

  ShareLinkItem copyWith({
    String? shareId,
    String? secretToken,
    String? shareUrl,
    String? rootId,
    String? path,
    ShareScope? scope,
    DateTime? expiresAt,
    int? maxDownloadCount,
    int? currentDownloadCount,
    bool? hasPassword,
    bool? isRevoked,
    DateTime? createdAt,
  }) {
    return ShareLinkItem(
      shareId: shareId ?? this.shareId,
      secretToken: secretToken ?? this.secretToken,
      shareUrl: shareUrl ?? this.shareUrl,
      rootId: rootId ?? this.rootId,
      path: path ?? this.path,
      scope: scope ?? this.scope,
      expiresAt: expiresAt ?? this.expiresAt,
      maxDownloadCount: maxDownloadCount ?? this.maxDownloadCount,
      currentDownloadCount: currentDownloadCount ?? this.currentDownloadCount,
      hasPassword: hasPassword ?? this.hasPassword,
      isRevoked: isRevoked ?? this.isRevoked,
      createdAt: createdAt ?? this.createdAt,
    );
  }
}

class ShareLinkManager {
  final ApiClient apiClient;
  final Map<String, ShareLinkItem> _activeLinks = {};

  ShareLinkManager({required this.apiClient});

  List<ShareLinkItem> get activeLinks => _activeLinks.values.toList();

  Future<ShareLinkItem> createShareLink(ShareLinkConfig config) async {
    // Max TTL is 30 days per Section 8 of HYBRID_NETWORKING_SYNC_ARCHITECTURE.md
    final clampedDays = config.expiresInDays.clamp(1, 30);
    final now = DateTime.now();
    final expiresAt = now.add(Duration(days: clampedDays));

    // Generate 256-bit cryptographically secure random secret
    final random = Random.secure();
    final secretBytes = List<int>.generate(32, (_) => random.nextInt(256));
    final secretToken = _toHex(secretBytes);

    // Compute SHA-256 / BLAKE3 hash for storage verification
    final hashedToken = sha256.convert(secretBytes).toString();
    final shareId = 'shr_${hashedToken.substring(0, 16)}';

    final shareUrl = '${apiClient.baseUrl}/share/$shareId#$secretToken';

    final item = ShareLinkItem(
      shareId: shareId,
      secretToken: secretToken,
      shareUrl: shareUrl,
      rootId: config.rootId,
      path: config.path,
      scope: config.scope,
      expiresAt: expiresAt,
      maxDownloadCount: config.maxDownloadCount,
      currentDownloadCount: 0,
      hasPassword: config.password != null && config.password!.isNotEmpty,
      isRevoked: false,
      createdAt: now,
    );

    _activeLinks[shareId] = item;
    return item;
  }

  Future<bool> revokeShareLink(String shareId) async {
    final item = _activeLinks[shareId];
    if (item == null) return false;

    _activeLinks[shareId] = item.copyWith(isRevoked: true);
    return true;
  }

  List<ShareLinkItem> listLinksForPath(String rootId, String path) {
    return _activeLinks.values
        .where((item) => item.rootId == rootId && item.path == path)
        .toList();
  }

  void recordDownload(String shareId) {
    final item = _activeLinks[shareId];
    if (item != null && item.isValid) {
      _activeLinks[shareId] = item.copyWith(
        currentDownloadCount: item.currentDownloadCount + 1,
      );
    }
  }

  static String _toHex(List<int> bytes) {
    return bytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
  }
}
