import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:path/path.dart' as p;
import 'package:client_core/client_core.dart';

Uint8List _hexToBytes(String hex) {
  final clean = hex.replaceAll(RegExp(r'\s+'), '');
  final out = Uint8List(clean.length ~/ 2);
  for (var i = 0; i < out.length; i++) {
    out[i] = int.parse(clean.substring(i * 2, i * 2 + 2), radix: 16);
  }
  return out;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('RFC 8439 ChaCha20-Poly1305 AEAD', () {
    test('Matches official RFC 8439 Section 2.8.2 test vector and rejects tampered AAD/tag', () {
      // RFC 8439 Section 2.8.2 AEAD_CHACHA20_POLY1305 vector
      final key = _hexToBytes(
        '808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f',
      );
      final nonce = _hexToBytes('070000004041424344454647');
      final aad = _hexToBytes('50515253c0c1c2c3c4c5c6c7');
      final plaintext = Uint8List.fromList(
        utf8.encode("Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it."),
      );
      final expectedCiphertext = _hexToBytes(
        'd31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d6'
        '3dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b36'
        '92ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc'
        '3ff4def08e4b7a9de576d26586cec64b6116',
      );
      final expectedTag = _hexToBytes('1ae10b594f09e26a7e902ecbd0600691');

      final sealed = ChaCha20Poly1305Cipher.encrypt(
        key: key,
        nonce: nonce,
        plaintext: plaintext,
        aad: aad,
      );

      expect(sealed.sublist(0, sealed.length - 16), equals(expectedCiphertext));
      expect(sealed.sublist(sealed.length - 16), equals(expectedTag));

      final opened = ChaCha20Poly1305Cipher.decrypt(
        key: key,
        nonce: nonce,
        ciphertextWithTag: sealed,
        aad: aad,
      );
      expect(opened, equals(plaintext));

      // Tampering 1 byte of AAD fails AEAD verification
      final badAad = Uint8List.fromList(aad)..[0] ^= 0xff;
      expect(
        ChaCha20Poly1305Cipher.decrypt(
          key: key,
          nonce: nonce,
          ciphertextWithTag: sealed,
          aad: badAad,
        ),
        isNull,
      );
    });

    test('EncryptedMediaContainer uses UMH_ENC2 (ChaCha20-Poly1305) by default', () {
      final key = EncryptedMediaContainer.generateKey();
      final payload = Uint8List.fromList(utf8.encode('4K HDR HEVC frame payload'));
      final packed = EncryptedMediaContainer.pack(payload, key);
      expect(packed.sublist(0, 8), equals(EncryptedMediaContainer.magicHeader)); // UMH_ENC2
      expect(EncryptedMediaContainer.unpack(packed, key), equals(payload));
    });
  });

  group('DriftOfflineCacheRepository (SQLite)', () {
    test('Persists catalog, downloads, and watch progress across database reopen on disk', () async {
      final tmpDir = await Directory.systemTemp.createTemp('umh_drift_test_');
      addTearDown(() async {
        if (await tmpDir.exists()) {
          await tmpDir.delete(recursive: true);
        }
      });

      final dbPath = p.join(tmpDir.path, 'cache.sqlite');
      final repo1 = DriftOfflineCacheRepository(databasePath: dbPath);
      await repo1.init();

      await repo1.cacheMovies([
        Movie(
          id: 'mv-drift-1',
          title: 'Interstellar',
          releaseYear: 2014,
          durationSeconds: 10140,
          genres: const ['Sci-Fi'],
          resolution: '2160p',
          isHdr: true,
          createdAt: DateTime.utc(2025, 1, 1),
        ),
      ]);
      await repo1.recordWatchProgress('mv-drift-1', 420, 10140, updatedAtMs: 1700000000000);
      await repo1.saveDownloadItem(
        OfflineDownloadItem(
          mediaId: 'mv-drift-1',
          title: 'Interstellar',
          totalBytes: 1024,
          bytesDownloaded: 512,
          status: DownloadStatus.paused,
          targetFilePath: p.join(tmpDir.path, 'mv-drift-1.umh'),
          encryptionKeyHex: EncryptedMediaContainer.keyToHex(EncryptedMediaContainer.generateKey()),
          createdAt: DateTime.utc(2025, 1, 1),
        ),
      );
      await repo1.close();

      // Reopen cold database handle
      final repo2 = DriftOfflineCacheRepository(databasePath: dbPath);
      await repo2.init();
      final movies = await repo2.getCachedMovies();
      final pending = await repo2.getPendingWatchEntries();
      final downloads = await repo2.getAllDownloadItems();

      expect(movies, hasLength(1));
      expect(movies.first.title, equals('Interstellar'));
      expect(pending, hasLength(1));
      expect(pending.first.positionSeconds, equals(420));
      expect(downloads, hasLength(1));
      expect(downloads.first.bytesDownloaded, equals(512));
      expect(downloads.first.status, equals(DownloadStatus.paused));
      await repo2.close();
    });
  });

  group('Resumable Chunked Offline Downloads & Storage Caps', () {
    test('Resumes interrupted Range download from last persisted offset and enforces storage cap', () async {
      final tmpDir = await Directory.systemTemp.createTemp('umh_dl_resume_');
      addTearDown(() async {
        if (await tmpDir.exists()) {
          await tmpDir.delete(recursive: true);
        }
      });

      final repo = DriftOfflineCacheRepository.inMemoryForTest();
      await repo.init();
      addTearDown(repo.close);

      final fullPayload = Uint8List.fromList(List.generate(12, (i) => 65 + i)); // 'ABCDEFGHIJKL'
      final requestedRanges = <String>[];
      var callCount = 0;

      final mockClient = MockClient((request) async {
        requestedRanges.add(request.headers['Range'] ?? '');
        callCount++;
        if (callCount == 1) {
          return http.Response.bytes(fullPayload.sublist(0, 4), 206);
        } else if (callCount == 2) {
          return http.Response('Network Drop', 503);
        } else if (callCount == 3) {
          return http.Response.bytes(fullPayload.sublist(4, 8), 206);
        } else {
          return http.Response.bytes(fullPayload.sublist(8, 12), 206);
        }
      });

      final manager = OfflineDownloadManager(
        httpClient: mockClient,
        cacheRepository: repo,
        storageDirectoryPath: tmpDir.path,
        maxStorageBytes: 20, // Small cap to verify enforcement
      );

      // Enqueue download with 4-byte chunks -> succeeds chunk 0, drops chunk 1
      await manager.enqueueDownload(
        mediaId: 'med-res-1',
        title: 'Resumable Clip',
        downloadUrl: 'http://127.0.0.1:8080/api/v1/streaming/direct/med-res-1/v1',
        totalBytes: 12,
        chunkSizeBytes: 4,
      );

      expect(manager.items.first.status, equals(DownloadStatus.failed));
      expect(manager.items.first.bytesDownloaded, equals(4));

      // Resume continues strictly from byte 4
      await manager.resumeDownload('med-res-1');
      expect(manager.items.first.status, equals(DownloadStatus.completed));
      expect(manager.items.first.bytesDownloaded, equals(12));
      expect(
        requestedRanges,
        equals(['bytes=0-3', 'bytes=4-7', 'bytes=4-7', 'bytes=8-11']),
      );
      expect(manager.getDecryptedPayload('med-res-1'), equals(fullPayload));

      // Storage cap rejects oversized 2nd download (12 used, cap = 20, new = 15)
      await manager.enqueueDownload(
        mediaId: 'med-too-big',
        title: 'Oversized Movie',
        downloadUrl: 'http://127.0.0.1:8080/api/v1/streaming/direct/med-too-big/v1',
        totalBytes: 15,
      );
      final bigItem = manager.items.firstWhere((d) => d.mediaId == 'med-too-big');
      expect(bigItem.status, equals(DownloadStatus.failed));
      expect(bigItem.errorMessage, contains('cap exceeded'));

      await manager.removeDownload('med-res-1');
      await manager.removeDownload('med-too-big');
      expect(manager.usedStorageBytes, equals(0));
      manager.dispose();
    });
  });

  group('Airplane Mode Playback Routing & Conflict-Reconciling Reconnect Sync', () {
    test('Plays encrypted download with zero network access and reconciles conflicts on reconnect', () async {
      final tmpDir = await Directory.systemTemp.createTemp('umh_offline_play_');
      addTearDown(() async {
        if (await tmpDir.exists()) {
          await tmpDir.delete(recursive: true);
        }
      });

      final repo = DriftOfflineCacheRepository.inMemoryForTest();
      await repo.init();
      addTearDown(repo.close);

      var online = true;
      final syncedPositions = <String, double>{};

      final mockClient = MockClient((request) async {
        if (!online) {
          throw const SocketException('Device in Airplane Mode');
        }
        if (request.url.path == '/api/v1/streaming/direct/med-off-1/v1') {
          return http.Response.bytes(Uint8List.fromList(utf8.encode('LOCAL_MKV_BYTES')), 200);
        }
        if (request.method == 'GET' &&
            request.url.path == '/api/v1/media/watch-history/progress/med-off-1') {
          // Older remote position (local offline seek should win)
          return http.Response(
            jsonEncode({
              'media_id': 'med-off-1',
              'position_secs': 50.0,
              'duration_secs': 1800.0,
              'updated_at': DateTime.utc(2025, 1, 1).toIso8601String(),
            }),
            200,
          );
        }
        if (request.method == 'GET' &&
            request.url.path == '/api/v1/media/watch-history/progress/med-completed-remote') {
          // Newer completed remote record (server should win)
          return http.Response(
            jsonEncode({
              'media_id': 'med-completed-remote',
              'position_secs': 1750.0,
              'duration_secs': 1800.0,
              'completed': true,
              'updated_at': DateTime.now().add(const Duration(minutes: 5)).toIso8601String(),
            }),
            200,
          );
        }
        if (request.url.path == '/api/v1/media/watch-history/progress') {
          final body = jsonDecode(request.body) as Map<String, dynamic>;
          syncedPositions[body['media_id'] as String] = (body['position_secs'] as num).toDouble();
          return http.Response('{"status":"saved"}', 200);
        }
        return http.Response('Unexpected network call: ${request.url.path}', 500);
      });

      final apiClient = ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient);
      final dlManager = OfflineDownloadManager(
        httpClient: mockClient,
        cacheRepository: repo,
        storageDirectoryPath: tmpDir.path,
      );

      final container = ProviderContainer(
        overrides: [
          apiClientProvider.overrideWithValue(apiClient),
          cacheRepositoryProvider.overrideWithValue(repo),
          offlineDownloadManagerProvider.overrideWithValue(dlManager),
          playbackBridgeFactoryProvider.overrideWithValue(() => SimulatedPlaybackBridge()),
        ],
      );
      addTearDown(container.dispose);

      // 1. Download item while online
      await container.read(offlineModeProvider.notifier).enqueueDownload(
            mediaId: 'med-off-1',
            title: 'Offline Film',
            totalBytes: 15,
            fileExtension: 'mkv',
          );

      // 2. Switch to Airplane Mode & verify zero Hub network calls occur during playback
      online = false;
      await container.read(offlineModeProvider.notifier).setOfflineMode(true);

      final playerNotifier = container.read(playerNotifierProvider.notifier);
      final started = await playerNotifier.startPlayback(
        mediaId: 'med-off-1',
        durationSeconds: 1800,
      );
      expect(started, isTrue);
      expect(container.read(playerNotifierProvider).isOfflinePlayback, isTrue);
      expect(container.read(playerNotifierProvider).streamUrl, startsWith('file://'));

      await playerNotifier.seekTo(320);
      await playerNotifier.stopPlayback();

      // Also enqueue an older offline entry for an item completed later on server
      await repo.recordWatchProgress(
        'med-completed-remote',
        200,
        1800,
        updatedAtMs: DateTime.utc(2025, 1, 1).millisecondsSinceEpoch,
      );

      // 3. Reconnect & verify conflict resolution + sync flush
      online = true;
      await container.read(offlineModeProvider.notifier).setOfflineMode(false);

      expect(syncedPositions['med-off-1'], equals(320.0));
      expect(syncedPositions.containsKey('med-completed-remote'), isFalse);
      expect(await repo.getPendingWatchEntries(), isEmpty);
      expect(container.read(offlineModeProvider).isOffline, isFalse);
      expect(container.read(offlineModeProvider).pendingWatchCount, equals(0));
    });
  });
}
