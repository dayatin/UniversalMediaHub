import 'dart:async';
import 'dart:convert';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:http/http.dart' as http;
import 'providers.dart';

/// Compile-time override for pre-configured default Cloudflare / Hub domain builds:
/// `flutter build apk --release --dart-define=UMH_DEFAULT_SERVER_URL=https://api.yourdomain.com`
const String kCompiledDefaultServerUrl = String.fromEnvironment(
  'UMH_DEFAULT_SERVER_URL',
  defaultValue: 'http://127.0.0.1:8080',
);

/// Optional Cloudflare Pages `/umh-config.json` discovery endpoint baked into builds:
/// `--dart-define=UMH_DISCOVERY_CONFIG_URL=https://universal-media-hub.pages.dev/umh-config.json`
const String kCompiledCloudflareDiscoveryUrl = String.fromEnvironment(
  'UMH_DISCOVERY_CONFIG_URL',
  defaultValue: '',
);

/// Offline SQLite / KV key storing the user's configured Hub URL override across restarts.
const String kServerUrlCacheKey = 'umh_server_url';

/// Signature for discovering a default Hub backend URL from Cloudflare `/umh-config.json`.
typedef CloudflareDiscoveryFn = Future<String?> Function();

Future<String?> defaultCloudflareDiscovery() async {
  if (kCompiledCloudflareDiscoveryUrl.trim().isEmpty) return null;
  final client = http.Client();
  try {
    final uri = Uri.tryParse(kCompiledCloudflareDiscoveryUrl.trim());
    if (uri == null || (uri.scheme != 'http' && uri.scheme != 'https')) return null;
    final res = await client.get(uri).timeout(const Duration(seconds: 3));
    if (res.statusCode < 200 || res.statusCode >= 300) return null;
    final decoded = jsonDecode(res.body);
    if (decoded is Map<String, dynamic>) {
      final rawApi = decoded['default_api_url'] as String?;
      if (rawApi != null && rawApi.trim().isNotEmpty) {
        return normalizeServerUrl(rawApi);
      }
    }
    return null;
  } catch (_) {
    return null;
  } finally {
    client.close();
  }
}

/// Overridable provider for Cloudflare Pages `/umh-config.json` auto-discovery.
final cloudflareDiscoveryFnProvider =
    Provider<CloudflareDiscoveryFn>((ref) => defaultCloudflareDiscovery);

/// Signature for probing whether a UMH Hub base URI is reachable.
typedef ServerProbeFn = Future<ServerProbeResult> Function(Uri baseUri);

class ServerProbeResult {
  final bool isReachable;
  final int? latencyMs;
  final String? message;

  const ServerProbeResult({
    required this.isReachable,
    this.latencyMs,
    this.message,
  });
}

/// Default HTTP reachability probe hitting `/api/v1/system/ping` (fallback `/health`).
Future<ServerProbeResult> defaultServerProbe(Uri baseUri) async {
  final client = http.Client();
  final sw = Stopwatch()..start();
  try {
    final pingUri = baseUri.replace(path: '/api/v1/system/ping');
    final res = await client.get(pingUri).timeout(const Duration(seconds: 4));
    sw.stop();
    if (res.statusCode >= 200 && res.statusCode < 300) {
      return ServerProbeResult(
        isReachable: true,
        latencyMs: sw.elapsedMilliseconds,
        message: 'Connected (${sw.elapsedMilliseconds}ms)',
      );
    }

    final healthUri = baseUri.replace(path: '/health');
    final healthRes = await client.get(healthUri).timeout(const Duration(seconds: 4));
    if (healthRes.statusCode >= 200 && healthRes.statusCode < 300) {
      return ServerProbeResult(
        isReachable: true,
        latencyMs: sw.elapsedMilliseconds,
        message: 'Connected (${sw.elapsedMilliseconds}ms)',
      );
    }

    return ServerProbeResult(
      isReachable: false,
      message: 'Hub responded with HTTP ${res.statusCode}',
    );
  } catch (e) {
    sw.stop();
    return ServerProbeResult(
      isReachable: false,
      message: 'Hub unreachable at $baseUri ($e)',
    );
  } finally {
    client.close();
  }
}

/// Overridable provider for reachability probes so widget/unit tests do not open real sockets.
final serverProbeFnProvider = Provider<ServerProbeFn>((ref) => defaultServerProbe);

/// Normalizes a user-entered domain or URL into a clean scheme+host+port origin string.
///
/// - Bare public/Tailscale MagicDNS domains (e.g. `media.yourdomain.com`) default to `https://`.
/// - Bare LAN/localhost/CGNAT hosts (`localhost`, `127.0.0.1`, `192.168.*`, `10.*`,
///   `172.16-31.*`, `100.64-127.*`, `*.local`) default to `http://`.
/// - Trailing slashes are stripped so `ApiClient` can append paths cleanly.
String normalizeServerUrl(String raw) {
  final trimmed = raw.trim();
  if (trimmed.isEmpty) {
    return _stripTrailingSlash(kCompiledDefaultServerUrl);
  }

  final hasAnyScheme = RegExp(r'^[a-zA-Z][a-zA-Z0-9+.-]*://').hasMatch(trimmed);
  final candidate = hasAnyScheme ? trimmed : '${_defaultSchemeForHost(trimmed)}://$trimmed';
  final parsed = Uri.tryParse(candidate);
  if (parsed == null ||
      (parsed.scheme != 'http' && parsed.scheme != 'https') ||
      parsed.host.isEmpty) {
    throw const FormatException(
      'Enter a valid domain or URL (e.g. https://media.yourdomain.com)',
    );
  }

  return _stripTrailingSlash(parsed.toString());
}

String _stripTrailingSlash(String url) {
  return url.replaceFirst(RegExp(r'/+$'), '');
}

/// Parses an onboarding link or pasted QR payload (`umh://connect?url=...&code=...`).
/// Returns null fields if `raw` is not a UMH connect URI.
({String? url, String? code}) parseUmhConnectUri(String raw) {
  final trimmed = raw.trim();
  if (!trimmed.toLowerCase().startsWith('umh://')) {
    return (url: null, code: null);
  }
  final parsed = Uri.tryParse(trimmed);
  if (parsed == null) return (url: null, code: null);
  final rawUrl = parsed.queryParameters['url'];
  final rawCode = parsed.queryParameters['code'];
  return (
    url: (rawUrl != null && rawUrl.trim().isNotEmpty) ? rawUrl.trim() : null,
    code: (rawCode != null && rawCode.trim().isNotEmpty) ? rawCode.trim().toUpperCase() : null,
  );
}

String _defaultSchemeForHost(String rawHostWithOptionalPort) {
  final hostOnly = rawHostWithOptionalPort
      .split('/')
      .first
      .split(':')
      .first
      .toLowerCase();
  if (hostOnly == 'localhost' ||
      hostOnly == '[::1]' ||
      hostOnly.endsWith('.local') ||
      hostOnly.startsWith('127.') ||
      hostOnly.startsWith('10.') ||
      hostOnly.startsWith('192.168.') ||
      _isPrivate172(hostOnly) ||
      _isTailscaleCgnat(hostOnly)) {
    return 'http';
  }
  return 'https';
}

bool _isPrivate172(String host) {
  if (!host.startsWith('172.')) return false;
  final parts = host.split('.');
  if (parts.length < 2) return false;
  final second = int.tryParse(parts[1]);
  return second != null && second >= 16 && second <= 31;
}

bool _isTailscaleCgnat(String host) {
  if (!host.startsWith('100.')) return false;
  final parts = host.split('.');
  if (parts.length < 2) return false;
  final second = int.tryParse(parts[1]);
  return second != null && second >= 64 && second <= 127;
}

class ServerConnectionState {
  final String serverUrl;
  final bool isInitialized;
  final bool isTesting;
  final bool isUsingOverride;
  final bool? isReachable;
  final int? latencyMs;
  final String? statusMessage;
  final String? errorMessage;

  const ServerConnectionState({
    required this.serverUrl,
    this.isInitialized = false,
    this.isTesting = false,
    this.isUsingOverride = false,
    this.isReachable,
    this.latencyMs,
    this.statusMessage,
    this.errorMessage,
  });

  /// Compact host label suitable for app headers and status badges.
  String get displayHost {
    final uri = Uri.tryParse(serverUrl);
    if (uri == null || uri.host.isEmpty) return serverUrl;
    return uri.hasPort ? '${uri.host}:${uri.port}' : uri.host;
  }

  ServerConnectionState copyWith({
    String? serverUrl,
    bool? isInitialized,
    bool? isTesting,
    bool? isUsingOverride,
    bool? isReachable,
    bool clearReachable = false,
    int? latencyMs,
    bool clearLatency = false,
    String? statusMessage,
    bool clearStatus = false,
    String? errorMessage,
    bool clearError = false,
  }) {
    return ServerConnectionState(
      serverUrl: serverUrl ?? this.serverUrl,
      isInitialized: isInitialized ?? this.isInitialized,
      isTesting: isTesting ?? this.isTesting,
      isUsingOverride: isUsingOverride ?? this.isUsingOverride,
      isReachable: clearReachable ? null : (isReachable ?? this.isReachable),
      latencyMs: clearLatency ? null : (latencyMs ?? this.latencyMs),
      statusMessage: clearStatus ? null : (statusMessage ?? this.statusMessage),
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }
}

/// Manages persistent UMH Hub domain configuration, Cloudflare auto-discovery,
/// and user overrides across restarts for Mobile, TV, and Desktop.
class ServerConnectionNotifier extends Notifier<ServerConnectionState> {
  @override
  ServerConnectionState build() {
    return ServerConnectionState(
      serverUrl: normalizeServerUrl(kCompiledDefaultServerUrl),
    );
  }

  /// Loads any saved user override first; otherwise auto-discovers the default
  /// Cloudflare domain (via `UMH_DISCOVERY_CONFIG_URL` -> `UMH_DEFAULT_SERVER_URL`).
  Future<String> initialize() async {
    try {
      final cache = ref.read(cacheRepositoryProvider);
      await cache.init();
      final saved = await cache.getString(kServerUrlCacheKey);
      if (saved != null && saved.trim().isNotEmpty) {
        final normalized = normalizeServerUrl(saved);
        ref.read(apiClientProvider).updateBaseUrl(normalized);
        state = state.copyWith(
          serverUrl: normalized,
          isInitialized: true,
          isUsingOverride: true,
          statusMessage: 'Saved override loaded',
          clearError: true,
        );
        return normalized;
      }
    } catch (_) {
      // Fall through to Cloudflare auto-discovery / compiled default.
    }

    final discovered = await _discoverDefaultUrl();
    ref.read(apiClientProvider).updateBaseUrl(discovered.url);
    state = state.copyWith(
      serverUrl: discovered.url,
      isInitialized: true,
      isUsingOverride: false,
      statusMessage: discovered.fromManifest
          ? 'Discovered default Cloudflare hub'
          : 'Using default hub (${discovered.url})',
      clearError: true,
    );
    return discovered.url;
  }

  Future<({String url, bool fromManifest})> _discoverDefaultUrl() async {
    try {
      final discoveryFn = ref.read(cloudflareDiscoveryFnProvider);
      final discovered = await discoveryFn();
      if (discovered != null && discovered.trim().isNotEmpty) {
        return (url: normalizeServerUrl(discovered), fromManifest: true);
      }
    } catch (_) {
      // Fall back safely to compiled default URL.
    }
    return (url: normalizeServerUrl(kCompiledDefaultServerUrl), fromManifest: false);
  }

  /// Normalizes, persists an explicit override, updates `ApiClient`, and tests reachability.
  Future<bool> saveServerUrl(String rawUrl, {bool testReachability = true}) async {
    late final String normalized;
    try {
      normalized = normalizeServerUrl(rawUrl);
    } on FormatException catch (e) {
      state = state.copyWith(
        errorMessage: e.message,
        clearStatus: true,
      );
      return false;
    }

    state = state.copyWith(
      serverUrl: normalized,
      isTesting: testReachability,
      isUsingOverride: true,
      clearError: true,
      statusMessage: 'Saving domain $normalized...',
    );

    final cache = ref.read(cacheRepositoryProvider);
    await cache.init();
    await cache.setString(kServerUrlCacheKey, normalized);
    ref.read(apiClientProvider).updateBaseUrl(normalized);

    if (!testReachability) {
      state = state.copyWith(
        isTesting: false,
        statusMessage: 'Saved $normalized',
        clearReachable: true,
        clearLatency: true,
      );
      return true;
    }

    final probeFn = ref.read(serverProbeFnProvider);
    final result = await probeFn(Uri.parse(normalized));
    state = state.copyWith(
      isTesting: false,
      isReachable: result.isReachable,
      latencyMs: result.latencyMs,
      clearLatency: result.latencyMs == null,
      statusMessage: result.isReachable ? result.message : 'Domain saved (offline/unreachable)',
      errorMessage: result.isReachable ? null : result.message,
      clearError: result.isReachable,
    );
    return result.isReachable;
  }

  /// Clears any saved override and re-discovers the default Cloudflare/compiled Hub URL.
  Future<void> resetToDefault() async {
    final cache = ref.read(cacheRepositoryProvider);
    await cache.init();
    await cache.remove(kServerUrlCacheKey);
    final discovered = await _discoverDefaultUrl();
    ref.read(apiClientProvider).updateBaseUrl(discovered.url);
    state = ServerConnectionState(
      serverUrl: discovered.url,
      isInitialized: true,
      isUsingOverride: false,
      statusMessage: discovered.fromManifest
          ? 'Reset to discovered default (${discovered.url})'
          : 'Reset to default (${discovered.url})',
    );
  }
}
