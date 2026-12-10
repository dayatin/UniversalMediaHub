import 'dart:async';
import 'dart:convert';
import '../models/auth.dart';
import '../models/media.dart';
import '../sync/download_item.dart';

class PendingWatchProgressEntry {
  final String mediaId;
  final int positionSeconds;
  final int durationSeconds;
  final int updatedAtMs;

  const PendingWatchProgressEntry({
    required this.mediaId,
    required this.positionSeconds,
    this.durationSeconds = 0,
    required this.updatedAtMs,
  });
}

abstract class OfflineCacheRepository {
  Future<void> init();
  Future<void> saveAuthTokens(TokenPair tokens);
  Future<TokenPair?> getAuthTokens();
  Future<void> clearAuthTokens();

  Future<void> saveAccount(Account account);
  Future<Account?> getAccount();
  Future<void> clearAccount();

  Future<void> saveActiveProfileId(String profileId);
  Future<String?> getActiveProfileId();

  Future<void> cacheMovies(List<Movie> movies);
  Future<List<Movie>> getCachedMovies();

  Future<void> cacheSeries(List<Series> seriesList);
  Future<List<Series>> getCachedSeries();

  Future<void> recordWatchProgress(
    String mediaId,
    int positionSeconds,
    int durationSeconds, {
    int? updatedAtMs,
  });
  Future<Map<String, int>> getPendingWatchProgress();
  Future<List<PendingWatchProgressEntry>> getPendingWatchEntries();
  Future<void> clearPendingWatchProgress(String mediaId);

  Future<void> saveDownloadItem(OfflineDownloadItem item);
  Future<List<OfflineDownloadItem>> getAllDownloadItems();
  Future<void> deleteDownloadItem(String mediaId);

  Future<void> setString(String key, String value);
  Future<String?> getString(String key);
  Future<void> remove(String key);
  Future<void> clearAll();
}

class InMemoryOfflineCacheRepository implements OfflineCacheRepository {
  final Map<String, dynamic> _store = {};
  final Map<String, PendingWatchProgressEntry> _pendingWatchEntries = {};
  final Map<String, OfflineDownloadItem> _downloads = {};

  @override
  Future<void> init() async {}

  @override
  Future<void> saveAuthTokens(TokenPair tokens) async {
    _store['auth_tokens'] = jsonEncode(tokens.toJson());
  }

  @override
  Future<TokenPair?> getAuthTokens() async {
    final raw = _store['auth_tokens'] as String?;
    if (raw == null) return null;
    return TokenPair.fromJson(jsonDecode(raw) as Map<String, dynamic>);
  }

  @override
  Future<void> clearAuthTokens() async {
    _store.remove('auth_tokens');
  }

  @override
  Future<void> saveAccount(Account account) async {
    _store['account'] = jsonEncode(account.toJson());
  }

  @override
  Future<Account?> getAccount() async {
    final raw = _store['account'] as String?;
    if (raw == null) return null;
    return Account.fromJson(jsonDecode(raw) as Map<String, dynamic>);
  }

  @override
  Future<void> clearAccount() async {
    _store.remove('account');
    _store.remove('active_profile_id');
  }

  @override
  Future<void> saveActiveProfileId(String profileId) async {
    _store['active_profile_id'] = profileId;
  }

  @override
  Future<String?> getActiveProfileId() async {
    return _store['active_profile_id'] as String?;
  }

  @override
  Future<void> cacheMovies(List<Movie> movies) async {
    _store['cached_movies'] = jsonEncode(movies.map((m) => m.toJson()).toList());
  }

  @override
  Future<List<Movie>> getCachedMovies() async {
    final raw = _store['cached_movies'] as String?;
    if (raw == null) return [];
    final list = jsonDecode(raw) as List<dynamic>;
    return list.map((m) => Movie.fromJson(m as Map<String, dynamic>)).toList();
  }

  @override
  Future<void> cacheSeries(List<Series> seriesList) async {
    _store['cached_series'] = jsonEncode(seriesList.map((s) => s.toJson()).toList());
  }

  @override
  Future<List<Series>> getCachedSeries() async {
    final raw = _store['cached_series'] as String?;
    if (raw == null) return [];
    final list = jsonDecode(raw) as List<dynamic>;
    return list.map((s) => Series.fromJson(s as Map<String, dynamic>)).toList();
  }

  @override
  Future<void> recordWatchProgress(
    String mediaId,
    int positionSeconds,
    int durationSeconds, {
    int? updatedAtMs,
  }) async {
    _pendingWatchEntries[mediaId] = PendingWatchProgressEntry(
      mediaId: mediaId,
      positionSeconds: positionSeconds,
      durationSeconds: durationSeconds,
      updatedAtMs: updatedAtMs ?? DateTime.now().millisecondsSinceEpoch,
    );
  }

  @override
  Future<Map<String, int>> getPendingWatchProgress() async {
    return Map.unmodifiable({
      for (final e in _pendingWatchEntries.entries) e.key: e.value.positionSeconds,
    });
  }

  @override
  Future<List<PendingWatchProgressEntry>> getPendingWatchEntries() async {
    return List.unmodifiable(_pendingWatchEntries.values);
  }

  @override
  Future<void> clearPendingWatchProgress(String mediaId) async {
    _pendingWatchEntries.remove(mediaId);
  }

  @override
  Future<void> saveDownloadItem(OfflineDownloadItem item) async {
    _downloads[item.mediaId] = item;
    _store['download_${item.mediaId}'] = jsonEncode(item.toJson());
  }

  @override
  Future<List<OfflineDownloadItem>> getAllDownloadItems() async {
    return List.unmodifiable(_downloads.values);
  }

  @override
  Future<void> deleteDownloadItem(String mediaId) async {
    _downloads.remove(mediaId);
    _store.remove('download_$mediaId');
  }

  @override
  Future<void> setString(String key, String value) async {
    _store[key] = value;
  }

  @override
  Future<String?> getString(String key) async {
    return _store[key] as String?;
  }

  @override
  Future<void> remove(String key) async {
    _store.remove(key);
  }

  @override
  Future<void> clearAll() async {
    _store.clear();
    _pendingWatchEntries.clear();
    _downloads.clear();
  }
}
