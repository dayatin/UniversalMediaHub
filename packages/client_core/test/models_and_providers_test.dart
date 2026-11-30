import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';

void main() {
  group('Client Core Domain Models', () {
    test('Account and Profile serialization and deserialization', () {
      final profile = Profile(
        id: 'prof-1',
        accountId: 'acc-1',
        name: 'Primary Profile',
        isKids: false,
        maxAgeRating: 18,
        hasPin: true,
        createdAt: DateTime(2026, 1, 1),
      );

      final account = Account(
        id: 'acc-1',
        username: 'alice',
        role: AccountRole.admin,
        profiles: [profile],
        createdAt: DateTime(2026, 1, 1),
      );

      final json = account.toJson();
      expect(json['username'], equals('alice'));
      expect(json['role'], equals('Admin'));
      expect(json['profiles'], hasLength(1));

      final restored = Account.fromJson(json);
      expect(restored.id, equals('acc-1'));
      expect(restored.username, equals('alice'));
      expect(restored.role, equals(AccountRole.admin));
      expect(restored.profiles.first.name, equals('Primary Profile'));
      expect(restored.profiles.first.hasPin, isTrue);
    });

    test('StorageRoot and StorageTelemetry models', () {
      final root = StorageRoot(
        id: 'root-1',
        name: 'Fast NVMe Pool',
        path: '/mnt/media',
        state: StorageLifecycleState.active,
        isRemovable: false,
        isEncrypted: true,
        totalBytes: 1000000000,
        usedBytes: 400000000,
        availableBytes: 600000000,
        lastProbedAt: DateTime(2026, 1, 1),
      );

      expect(root.usedPercentage, closeTo(0.4, 0.001));

      final json = root.toJson();
      expect(json['state'], equals('Active'));

      final restored = StorageRoot.fromJson(json);
      expect(restored.name, equals('Fast NVMe Pool'));
      expect(restored.state, equals(StorageLifecycleState.active));
      expect(restored.isEncrypted, isTrue);

      final telemetry = StorageTelemetry.fromJson({
        'total_storage_bytes': 1000000,
        'used_storage_bytes': 400000,
        'free_storage_bytes': 600000,
        'active_roots_count': 2,
        'offline_roots_count': 0,
      });
      expect(telemetry.activeRootsCount, equals(2));
      expect(telemetry.freeStorageBytes, equals(600000));
    });

    test('Media models: Movie, Episode, Series, and PlaybackState', () {
      expect(PlaybackState.fromProgress(0.01), equals(PlaybackState.unplayed));
      expect(PlaybackState.fromProgress(0.50), equals(PlaybackState.inProgress));
      expect(PlaybackState.fromProgress(0.95), equals(PlaybackState.completed));

      final movie = Movie(
        id: 'mov-1',
        title: 'Cyberpunk Odyssey',
        releaseYear: 2026,
        durationSeconds: 7200,
        genres: ['Sci-Fi', 'Thriller'],
        resolution: '4K',
        isHdr: true,
        watchProgress: 0.45,
        createdAt: DateTime(2026, 1, 1),
      );

      final json = movie.toJson();
      expect(json['title'], equals('Cyberpunk Odyssey'));
      expect(json['is_hdr'], isTrue);

      final restored = Movie.fromJson(json);
      expect(restored.title, equals('Cyberpunk Odyssey'));
      expect(restored.resolution, equals('4K'));
      expect(restored.genres, contains('Sci-Fi'));
    });

    test('File models: FileNode and FileMetadata', () {
      final node = FileNode(
        id: 'node-1',
        rootId: 'root-1',
        path: '/movies/film.mkv',
        name: 'film.mkv',
        type: FileNodeType.file,
        sizeBytes: 4000000000,
        mimeType: 'video/x-matroska',
        modifiedAt: DateTime(2026, 1, 1),
        blake3Hash: 'abcdef0123456789',
      );

      expect(node.isDirectory, isFalse);
      final json = node.toJson();
      expect(json['name'], equals('film.mkv'));
      expect(json['blake3_hash'], equals('abcdef0123456789'));

      final restored = FileNode.fromJson(json);
      expect(restored.name, equals('film.mkv'));
      expect(restored.sizeBytes, equals(4000000000));
    });

    test('Streaming models: PlaybackDecision and StreamQualityTier', () {
      final tier = StreamQualityTier(
        tierIndex: 1,
        label: '1080p (4 Mbps)',
        width: 1920,
        height: 1080,
        bitrateBps: 4000000,
        fps: 60,
      );

      final decision = PlaybackDecision(
        strategy: PlaybackStrategy.transcodeHls,
        transcodeReason: 'Container remux required for web client',
        qualityLadder: [tier],
      );

      expect(decision.strategy, equals(PlaybackStrategy.transcodeHls));
      expect(decision.qualityLadder, hasLength(1));
      expect(decision.qualityLadder.first.width, equals(1920));
    });
  });

  group('OfflineCacheRepository', () {
    test('Persists and retrieves tokens, accounts, and cached media', () async {
      final repo = InMemoryOfflineCacheRepository();
      await repo.init();

      final tokens = TokenPair(
        accessToken: 'access-123',
        refreshToken: 'refresh-456',
        expiresIn: 900,
      );
      await repo.saveAuthTokens(tokens);

      final retrievedTokens = await repo.getAuthTokens();
      expect(retrievedTokens, isNotNull);
      expect(retrievedTokens!.accessToken, equals('access-123'));
      expect(retrievedTokens.refreshToken, equals('refresh-456'));

      // Cache movies
      final movie = Movie(
        id: 'm-1',
        title: 'Offline Cached Movie',
        durationSeconds: 3600,
        genres: ['Action'],
        resolution: '1080p',
        isHdr: false,
        createdAt: DateTime(2026, 1, 1),
      );
      await repo.cacheMovies([movie]);

      final cached = await repo.getCachedMovies();
      expect(cached, hasLength(1));
      expect(cached.first.title, equals('Offline Cached Movie'));

      // Watch progress
      await repo.recordWatchProgress('m-1', 1200, 3600);
      final pending = await repo.getPendingWatchProgress();
      expect(pending['m-1'], equals(1200));

      await repo.clearPendingWatchProgress('m-1');
      final pendingAfter = await repo.getPendingWatchProgress();
      expect(pendingAfter.containsKey('m-1'), isFalse);
    });
  });

  group('ApiClient Token Management', () {
    test('Sets and clears tokens correctly', () {
      final client = ApiClient(baseUrl: 'http://127.0.0.1:8080');
      expect(client.accessToken, isNull);

      client.setTokens(accessToken: 'tok-a', refreshToken: 'tok-b');
      expect(client.accessToken, equals('tok-a'));
      expect(client.refreshToken, equals('tok-b'));

      client.clearTokens();
      expect(client.accessToken, isNull);
      expect(client.refreshToken, isNull);
    });

    test('Generates HLS Master Playlist URL', () {
      final client = ApiClient(baseUrl: 'http://127.0.0.1:8080');
      final url = client.getHlsMasterPlaylistUrl('session-xyz');
      expect(url, equals('http://127.0.0.1:8080/api/v1/streaming/hls/session-xyz/master.m3u8'));
    });
  });

  group('Riverpod Providers State Logic', () {
    test('FilesNotifier navigation logic', () async {
      final container = ProviderContainer();
      final notifier = container.read(filesNotifierProvider.notifier);

      expect(container.read(filesNotifierProvider).currentPath, equals('/'));
      await notifier.navigateTo('/movies/action');
      expect(container.read(filesNotifierProvider).currentPath, equals('/movies/action'));

      await notifier.navigateUp();
      expect(container.read(filesNotifierProvider).currentPath, equals('/movies'));

      await notifier.navigateUp();
      expect(container.read(filesNotifierProvider).currentPath, equals('/'));

      container.dispose();
    });

    test('PlayerNotifier playback state management', () {
      final container = ProviderContainer();
      final notifier = container.read(playerNotifierProvider.notifier);

      expect(container.read(playerNotifierProvider).isPlaying, isFalse);
      expect(container.read(playerNotifierProvider).currentPositionSeconds, equals(0));

      notifier.updatePosition(45);
      expect(container.read(playerNotifierProvider).currentPositionSeconds, equals(45));

      notifier.selectQualityTier(2);
      expect(container.read(playerNotifierProvider).selectedQualityTierIndex, equals(2));

      notifier.setPlaying(true);
      expect(container.read(playerNotifierProvider).isPlaying, isTrue);

      container.dispose();
    });
  });
}
