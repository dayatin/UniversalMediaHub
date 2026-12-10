import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'package:drift/drift.dart';
import 'package:drift/native.dart';
import 'package:path/path.dart' as p;
import '../models/auth.dart';
import '../models/media.dart';
import '../sync/download_item.dart';
import 'cache_repository.dart';

/// Drift-backed SQLite database persisting offline media catalogs, download queues, and watch progress.
class UmhDriftDatabase extends GeneratedDatabase {
  UmhDriftDatabase(super.executor);

  factory UmhDriftDatabase.memory() {
    driftRuntimeOptions.dontWarnAboutMultipleDatabases = true;
    return UmhDriftDatabase(NativeDatabase.memory());
  }

  factory UmhDriftDatabase.file(String filePath) {
    driftRuntimeOptions.dontWarnAboutMultipleDatabases = true;
    return UmhDriftDatabase(NativeDatabase(File(filePath)));
  }

  @override
  int get schemaVersion => 1;

  @override
  Iterable<TableInfo<Table, dynamic>> get allTables => const [];

  @override
  MigrationStrategy get migration => MigrationStrategy(
        onCreate: (m) async {
          await _ensureSchema();
        },
        beforeOpen: (details) async {
          await customStatement('PRAGMA journal_mode=WAL;');
          await _ensureSchema();
        },
      );

  Future<void> _ensureSchema() async {
    await customStatement('''
      CREATE TABLE IF NOT EXISTS cached_movies (
        id TEXT PRIMARY KEY,
        json_data TEXT NOT NULL,
        updated_at INTEGER NOT NULL
      );
    ''');
    await customStatement('''
      CREATE TABLE IF NOT EXISTS cached_series (
        id TEXT PRIMARY KEY,
        json_data TEXT NOT NULL,
        updated_at INTEGER NOT NULL
      );
    ''');
    await customStatement('''
      CREATE TABLE IF NOT EXISTS pending_watch_progress (
        media_id TEXT PRIMARY KEY,
        position_secs INTEGER NOT NULL,
        duration_secs INTEGER NOT NULL,
        updated_at_ms INTEGER NOT NULL
      );
    ''');
    await customStatement('''
      CREATE TABLE IF NOT EXISTS offline_downloads (
        media_id TEXT PRIMARY KEY,
        json_data TEXT NOT NULL,
        bytes_downloaded INTEGER NOT NULL,
        total_bytes INTEGER NOT NULL,
        updated_at_ms INTEGER NOT NULL
      );
    ''');
    await customStatement('''
      CREATE TABLE IF NOT EXISTS kv_store (
        k TEXT PRIMARY KEY,
        v TEXT NOT NULL
      );
    ''');
  }
}

/// Persistent SQLite offline cache repository powered by `drift`.
///
/// Opens a persistent database file via `path_provider` when available and gracefully falls back
/// to an in-process SQLite `NativeDatabase.memory()` instance in headless unit/widget test isolates.
class DriftOfflineCacheRepository implements OfflineCacheRepository {
  final String? databasePath;
  final bool inMemory;

  UmhDriftDatabase? _db;
  Completer<UmhDriftDatabase>? _opening;

  DriftOfflineCacheRepository({
    this.databasePath,
    this.inMemory = false,
  });

  factory DriftOfflineCacheRepository.inMemoryForTest() {
    return DriftOfflineCacheRepository(inMemory: true);
  }

  Future<UmhDriftDatabase> _ensureDb() async {
    if (_db != null) return _db!;
    if (_opening != null) return _opening!.future;

    final completer = Completer<UmhDriftDatabase>();
    _opening = completer;

    try {
      UmhDriftDatabase db;
      if (inMemory) {
        db = UmhDriftDatabase.memory();
      } else if (databasePath != null && databasePath!.isNotEmpty) {
        final parent = File(databasePath!).parent;
        if (!await parent.exists()) {
          await parent.create(recursive: true);
        }
        db = UmhDriftDatabase.file(databasePath!);
      } else {
        final appDataDir = _resolveDefaultSupportDirectory();
        if (appDataDir == null) {
          // Pure test / sandbox environments fall back to in-memory SQLite cleanly.
          db = UmhDriftDatabase.memory();
        } else {
          final dir = Directory(p.join(appDataDir, 'UniversalMediaHub'));
          if (!await dir.exists()) {
            await dir.create(recursive: true);
          }
          db = UmhDriftDatabase.file(p.join(dir.path, 'umh_offline_cache.sqlite'));
        }
      }

      // Trigger migration eagerly on open so tables are ready immediately.
      await db.customSelect('SELECT 1').get();
      _db = db;
      completer.complete(db);
      return db;
    } catch (e, st) {
      completer.completeError(e, st);
      rethrow;
    } finally {
      _opening = null;
    }
  }

  String? _resolveDefaultSupportDirectory() {
    if (Platform.environment.containsKey('FLUTTER_TEST')) {
      return null;
    }
    if (Platform.isWindows) {
      return Platform.environment['LOCALAPPDATA'] ?? Platform.environment['APPDATA'];
    }
    if (Platform.isMacOS) {
      final home = Platform.environment['HOME'];
      return home != null ? p.join(home, 'Library', 'Application Support') : null;
    }
    final xdg = Platform.environment['XDG_DATA_HOME'];
    if (xdg != null && xdg.isNotEmpty) return xdg;
    final home = Platform.environment['HOME'];
    return home != null ? p.join(home, '.local', 'share') : null;
  }

  Future<void> _ensureDbReady() async => _ensureDb();

  @override
  Future<void> init() async {
    await _ensureDbReady();
  }

  Future<void> close() async {
    await _db?.close();
    _db = null;
  }

  @override
  Future<void> saveAuthTokens(TokenPair tokens) async {
    await setString('auth_tokens', jsonEncode(tokens.toJson()));
  }

  @override
  Future<TokenPair?> getAuthTokens() async {
    final raw = await getString('auth_tokens');
    if (raw == null) return null;
    return TokenPair.fromJson(jsonDecode(raw) as Map<String, dynamic>);
  }

  @override
  Future<void> clearAuthTokens() async {
    await remove('auth_tokens');
  }

  @override
  Future<void> saveAccount(Account account) async {
    await setString('account', jsonEncode(account.toJson()));
  }

  @override
  Future<Account?> getAccount() async {
    final raw = await getString('account');
    if (raw == null) return null;
    return Account.fromJson(jsonDecode(raw) as Map<String, dynamic>);
  }

  @override
  Future<void> clearAccount() async {
    await remove('account');
    await remove('active_profile_id');
  }

  @override
  Future<void> saveActiveProfileId(String profileId) async {
    await setString('active_profile_id', profileId);
  }

  @override
  Future<String?> getActiveProfileId() async {
    return getString('active_profile_id');
  }

  @override
  Future<void> cacheMovies(List<Movie> movies) async {
    final db = await _ensureDb();
    final now = DateTime.now().millisecondsSinceEpoch;
    await db.transaction(() async {
      await db.customStatement('DELETE FROM cached_movies;');
      for (final m in movies) {
        await db.customInsert(
          'INSERT OR REPLACE INTO cached_movies (id, json_data, updated_at) VALUES (?, ?, ?)',
          variables: [
            Variable.withString(m.id),
            Variable.withString(jsonEncode(m.toJson())),
            Variable.withInt(now),
          ],
        );
      }
    });
  }

  @override
  Future<List<Movie>> getCachedMovies() async {
    final db = await _ensureDb();
    final rows = await db.customSelect('SELECT json_data FROM cached_movies ORDER BY updated_at DESC').get();
    return rows
        .map((r) => Movie.fromJson(jsonDecode(r.read<String>('json_data')) as Map<String, dynamic>))
        .toList();
  }

  @override
  Future<void> cacheSeries(List<Series> seriesList) async {
    final db = await _ensureDb();
    final now = DateTime.now().millisecondsSinceEpoch;
    await db.transaction(() async {
      await db.customStatement('DELETE FROM cached_series;');
      for (final s in seriesList) {
        await db.customInsert(
          'INSERT OR REPLACE INTO cached_series (id, json_data, updated_at) VALUES (?, ?, ?)',
          variables: [
            Variable.withString(s.id),
            Variable.withString(jsonEncode(s.toJson())),
            Variable.withInt(now),
          ],
        );
      }
    });
  }

  @override
  Future<List<Series>> getCachedSeries() async {
    final db = await _ensureDb();
    final rows = await db.customSelect('SELECT json_data FROM cached_series ORDER BY updated_at DESC').get();
    return rows
        .map((r) => Series.fromJson(jsonDecode(r.read<String>('json_data')) as Map<String, dynamic>))
        .toList();
  }

  @override
  Future<void> recordWatchProgress(
    String mediaId,
    int positionSeconds,
    int durationSeconds, {
    int? updatedAtMs,
  }) async {
    final db = await _ensureDb();
    final ts = updatedAtMs ?? DateTime.now().millisecondsSinceEpoch;
    await db.customInsert(
      'INSERT OR REPLACE INTO pending_watch_progress (media_id, position_secs, duration_secs, updated_at_ms) VALUES (?, ?, ?, ?)',
      variables: [
        Variable.withString(mediaId),
        Variable.withInt(positionSeconds),
        Variable.withInt(durationSeconds),
        Variable.withInt(ts),
      ],
    );
  }

  @override
  Future<Map<String, int>> getPendingWatchProgress() async {
    final entries = await getPendingWatchEntries();
    return Map.unmodifiable({for (final e in entries) e.mediaId: e.positionSeconds});
  }

  @override
  Future<List<PendingWatchProgressEntry>> getPendingWatchEntries() async {
    final db = await _ensureDb();
    final rows = await db
        .customSelect(
          'SELECT media_id, position_secs, duration_secs, updated_at_ms FROM pending_watch_progress ORDER BY updated_at_ms ASC',
        )
        .get();
    return rows
        .map(
          (r) => PendingWatchProgressEntry(
            mediaId: r.read<String>('media_id'),
            positionSeconds: r.read<int>('position_secs'),
            durationSeconds: r.read<int>('duration_secs'),
            updatedAtMs: r.read<int>('updated_at_ms'),
          ),
        )
        .toList();
  }

  @override
  Future<void> clearPendingWatchProgress(String mediaId) async {
    final db = await _ensureDb();
    await db.customUpdate(
      'DELETE FROM pending_watch_progress WHERE media_id = ?',
      variables: [Variable.withString(mediaId)],
    );
  }

  @override
  Future<void> saveDownloadItem(OfflineDownloadItem item) async {
    final db = await _ensureDb();
    final now = DateTime.now().millisecondsSinceEpoch;
    await db.customInsert(
      'INSERT OR REPLACE INTO offline_downloads (media_id, json_data, bytes_downloaded, total_bytes, updated_at_ms) VALUES (?, ?, ?, ?, ?)',
      variables: [
        Variable.withString(item.mediaId),
        Variable.withString(jsonEncode(item.toJson())),
        Variable.withInt(item.bytesDownloaded),
        Variable.withInt(item.totalBytes),
        Variable.withInt(now),
      ],
    );
  }

  @override
  Future<List<OfflineDownloadItem>> getAllDownloadItems() async {
    final db = await _ensureDb();
    final rows = await db
        .customSelect('SELECT json_data FROM offline_downloads ORDER BY updated_at_ms DESC')
        .get();
    return rows
        .map(
          (r) => OfflineDownloadItem.fromJson(
            jsonDecode(r.read<String>('json_data')) as Map<String, dynamic>,
          ),
        )
        .toList();
  }

  @override
  Future<void> deleteDownloadItem(String mediaId) async {
    final db = await _ensureDb();
    await db.customUpdate(
      'DELETE FROM offline_downloads WHERE media_id = ?',
      variables: [Variable.withString(mediaId)],
    );
  }

  @override
  Future<void> setString(String key, String value) async {
    final db = await _ensureDb();
    await db.customInsert(
      'INSERT OR REPLACE INTO kv_store (k, v) VALUES (?, ?)',
      variables: [
        Variable.withString(key),
        Variable.withString(value),
      ],
    );
  }

  @override
  Future<String?> getString(String key) async {
    final db = await _ensureDb();
    final rows = await db
        .customSelect(
          'SELECT v FROM kv_store WHERE k = ? LIMIT 1',
          variables: [Variable.withString(key)],
        )
        .get();
    if (rows.isEmpty) return null;
    return rows.first.read<String>('v');
  }

  @override
  Future<void> remove(String key) async {
    final db = await _ensureDb();
    await db.customUpdate(
      'DELETE FROM kv_store WHERE k = ?',
      variables: [Variable.withString(key)],
    );
  }

  @override
  Future<void> clearAll() async {
    final db = await _ensureDb();
    await db.transaction(() async {
      await db.customStatement('DELETE FROM cached_movies;');
      await db.customStatement('DELETE FROM cached_series;');
      await db.customStatement('DELETE FROM pending_watch_progress;');
      await db.customStatement('DELETE FROM offline_downloads;');
      await db.customStatement('DELETE FROM kv_store;');
    });
  }
}
