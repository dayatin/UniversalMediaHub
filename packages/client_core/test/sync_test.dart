import 'dart:convert';
import 'dart:typed_data';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:client_core/client_core.dart';

void main() {
  group('EncryptedMediaContainer', () {
    test('Encrypts and decrypts media bytes with key verification', () {
      final key = EncryptedMediaContainer.generateKey();
      final originalData = utf8.encode('Top Secret 4K Video Segment Data Buffer');

      final packed = EncryptedMediaContainer.pack(Uint8List.fromList(originalData), key);
      expect(packed.length, greaterThan(originalData.length));

      // Unpack with correct key
      final unpacked = EncryptedMediaContainer.unpack(packed, key);
      expect(utf8.decode(unpacked), equals('Top Secret 4K Video Segment Data Buffer'));

      // Unpack with wrong key fails
      final wrongKey = EncryptedMediaContainer.generateKey();
      expect(
        () => EncryptedMediaContainer.unpack(packed, wrongKey),
        throwsA(isA<EncryptedContainerException>()),
      );

      // Tampered data fails HMAC check
      final tampered = Uint8List.fromList(packed);
      tampered[tampered.length - 1] ^= 0xFF; // Flip bit in tag
      expect(
        () => EncryptedMediaContainer.unpack(tampered, key),
        throwsA(isA<EncryptedContainerException>()),
      );
    });

    test('Key hex encoding and decoding round-trip', () {
      final key = EncryptedMediaContainer.generateKey();
      final hex = EncryptedMediaContainer.keyToHex(key);
      expect(hex.length, equals(64));

      final restored = EncryptedMediaContainer.hexToKey(hex);
      expect(restored, equals(key));
    });
  });

  group('OfflineDownloadItem', () {
    test('Calculates progress ratio and serializes cleanly', () {
      final item = OfflineDownloadItem(
        mediaId: 'm-1',
        title: 'Cyberpunk Odyssey',
        totalBytes: 1000,
        bytesDownloaded: 750,
        status: DownloadStatus.downloading,
        targetFilePath: '/offline/m-1.umh',
        encryptionKeyHex: 'abcdef0123',
        createdAt: DateTime(2026, 1, 1),
      );

      expect(item.progressRatio, equals(0.75));

      final json = item.toJson();
      expect(json['status'], equals('downloading'));

      final restored = OfflineDownloadItem.fromJson(json);
      expect(restored.mediaId, equals('m-1'));
      expect(restored.progressRatio, equals(0.75));
    });
  });

  group('OfflineDownloadManager', () {
    test('Enqueues download, stores encrypted bytes, and returns decrypted payload', () async {
      final mockClient = MockClient((request) async {
        return http.Response.bytes(utf8.encode('Mock Media Stream Payload 12345'), 200);
      });

      final cacheRepo = InMemoryOfflineCacheRepository();
      final manager = OfflineDownloadManager(
        httpClient: mockClient,
        cacheRepository: cacheRepo,
      );

      await manager.enqueueDownload(
        mediaId: 'med-99',
        title: 'Downloaded SciFi Movie',
        downloadUrl: 'http://127.0.0.1:8080/stream',
        totalBytes: 32,
      );

      expect(manager.items, hasLength(1));
      expect(manager.items.first.status, equals(DownloadStatus.completed));

      final decrypted = manager.getDecryptedPayload('med-99');
      expect(decrypted, isNotNull);
      expect(utf8.decode(decrypted!), equals('Mock Media Stream Payload 12345'));

      manager.dispose();
    });
  });

  group('OfflineSyncCoordinator', () {
    test('Flushes pending watch bookmarks to Hub API upon reconnection', () async {
      final reportedBookmarks = <String, int>{};
      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/media/watch-history/progress') {
          final body = jsonDecode(request.body) as Map<String, dynamic>;
          reportedBookmarks[body['media_id'] as String] = body['position_seconds'] as int;
          return http.Response('{"status":"ok"}', 200);
        }
        return http.Response('Not Found', 404);
      });

      final apiClient = ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient);
      final cacheRepo = InMemoryOfflineCacheRepository();

      // Record offline progress
      await cacheRepo.recordWatchProgress('film-1', 450, 7200);
      await cacheRepo.recordWatchProgress('film-2', 1200, 7200);

      final coordinator = OfflineSyncCoordinator(
        apiClient: apiClient,
        cacheRepository: cacheRepo,
      );

      final count = await coordinator.synchronizePendingWatchHistory();
      expect(count, equals(2));
      expect(reportedBookmarks['film-1'], equals(450));
      expect(reportedBookmarks['film-2'], equals(1200));

      final remaining = await cacheRepo.getPendingWatchProgress();
      expect(remaining, isEmpty);
    });
  });
}
