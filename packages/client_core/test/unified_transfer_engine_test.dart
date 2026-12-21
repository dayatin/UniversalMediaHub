import 'dart:convert';
import 'dart:typed_data';
import 'package:client_core/client_core.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  group('Subphase 5.1.1: UnifiedTransferEngine (upload, Range resume, retry, BLAKE3, throttling, history)', () {
    test('uploads chunked with retry on transient error, verifies BLAKE3, and records history', () async {
      final payload = Uint8List.fromList(utf8.encode('unified-transfer-engine-payload-0123456789'));
      final expectedHash = blake3Hex(payload);
      var chunkAttempts = 0;

      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/files/upload/init') {
          return http.Response(
            jsonEncode({'upload_id': 'up-unified-1', 'chunk_size_bytes': 16}),
            200,
          );
        }
        if (request.url.path.startsWith('/api/v1/files/upload/up-unified-1/chunk/')) {
          chunkAttempts++;
          if (chunkAttempts == 1) {
            return http.Response('transient 503', 503);
          }
          return http.Response('{"ok":true}', 200);
        }
        if (request.url.path == '/api/v1/files/upload/up-unified-1/commit') {
          return http.Response(
            jsonEncode({
              'upload_id': 'up-unified-1',
              'path': '/Docs/file.bin',
              'size_bytes': payload.length,
              'blake3_hex': expectedHash,
            }),
            200,
          );
        }
        return http.Response('not found', 404);
      });

      final engine = UnifiedTransferEngine(
        apiClient: ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient),
        baseBackoffMs: 10,
      );
      addTearDown(engine.dispose);

      final entry = await engine.executeUpload(
        taskId: 'tx-up-1',
        rootId: 'root_1',
        remotePath: '/Docs/file.bin',
        bytes: payload,
        priority: TransferPriority.high,
      );

      expect(entry.finalStatus, equals(TransferTaskStatus.completed));
      expect(entry.verifiedBlake3, equals(expectedHash));
      expect(entry.attempts, greaterThanOrEqualTo(2));
      expect(engine.history, hasLength(1));
    });

    test('resumes HTTP Range download from existing prefix and rejects BLAKE3 mismatch', () async {
      final fullBytes = Uint8List.fromList(utf8.encode('0123456789abcdefghij'));
      final prefix = Uint8List.sublistView(fullBytes, 0, 8);
      final expectedHash = blake3Hex(fullBytes);
      final seenRanges = <String>[];

      final rangeClient = MockClient((request) async {
        final range = request.headers['Range'] ?? '';
        seenRanges.add(range);
        final match = RegExp(r'bytes=(\d+)-(\d+)').firstMatch(range)!;
        final start = int.parse(match.group(1)!);
        final end = int.parse(match.group(2)!);
        return http.Response.bytes(fullBytes.sublist(start, end + 1), 206);
      });

      final engine = UnifiedTransferEngine(
        apiClient: ApiClient(baseUrl: 'http://127.0.0.1:8080'),
        baseBackoffMs: 5,
      );
      addTearDown(engine.dispose);

      final okRes = await engine.executeResumableDownload(
        taskId: 'tx-dl-1',
        rootId: 'root_1',
        remotePath: '/Video/clip.mp4',
        downloadUri: Uri.parse('http://127.0.0.1:8080/api/v1/files/download'),
        totalBytes: fullBytes.length,
        chunkSizeBytes: 6,
        existingPrefix: prefix,
        expectedBlake3: expectedHash,
        httpClient: rangeClient,
      );

      expect(okRes.bytes, equals(fullBytes));
      expect(seenRanges, equals(['bytes=8-13', 'bytes=14-19']));
      expect(okRes.history.verifiedBlake3, equals(expectedHash));

      // Verify BLAKE3 mismatch throws and records failed history.
      await expectLater(
        engine.executeResumableDownload(
          taskId: 'tx-dl-bad',
          rootId: 'root_1',
          remotePath: '/Video/clip.mp4',
          downloadUri: Uri.parse('http://127.0.0.1:8080/api/v1/files/download'),
          totalBytes: fullBytes.length,
          chunkSizeBytes: 10,
          expectedBlake3: 'ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff',
          httpClient: rangeClient,
        ),
        throwsStateError,
      );
      expect(engine.history.last.finalStatus, equals(TransferTaskStatus.failed));
    });

    test('BandwidthTokenBucket enforces bytes/sec throttle wait', () {
      final bucket = BandwidthTokenBucket(limitBytesPerSec: 1000);
      expect(bucket.consume(1000), equals(Duration.zero));
      final wait = bucket.consume(500);
      expect(wait.inMilliseconds, greaterThanOrEqualTo(450));
    });
  });
}
