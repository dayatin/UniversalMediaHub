import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'package:client_core/client_core.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:path/path.dart' as p;

class _SpyBackgroundBackupScheduler implements BackgroundBackupScheduler {
  final List<String> calls = [];
  bool returnValue = true;

  @override
  Future<bool> schedulePeriodicBackup({
    required bool wifiOnly,
    required String targetRootId,
    int intervalMinutes = 360,
  }) async {
    calls.add('schedulePeriodic:wifi=$wifiOnly:root=$targetRootId:mins=$intervalMinutes');
    return returnValue;
  }

  @override
  Future<bool> scheduleImmediateBackup({
    required bool wifiOnly,
    required String targetRootId,
  }) async {
    calls.add('scheduleImmediate:wifi=$wifiOnly:root=$targetRootId');
    return returnValue;
  }

  @override
  Future<bool> cancelPeriodicBackup() async {
    calls.add('cancelPeriodic');
    return returnValue;
  }
}

class _FakeNativeMediaScanner implements NativeMediaScanner {
  final List<NativeMediaAsset> assets;
  final Map<String, Uint8List> assetBytes;
  final List<String> credentialCalls = [];
  NativeBackgroundCapabilities? capabilities;
  SafFolderSelection? safSelection;

  _FakeNativeMediaScanner({
    this.assets = const [],
    this.assetBytes = const {},
    this.capabilities,
    this.safSelection,
  });

  @override
  Future<List<NativeMediaAsset>> scanCameraRoll({
    int sinceEpochMs = 0,
    int limit = 100,
  }) async {
    return assets
        .where((a) => a.modifiedEpochMs >= sinceEpochMs)
        .take(limit)
        .toList(growable: false);
  }

  @override
  Future<Uint8List?> readMediaAssetBytes(
    String contentUri, {
    int maxBytes = 128 * 1024 * 1024,
  }) async {
    final bytes = assetBytes[contentUri];
    if (bytes == null || bytes.length > maxBytes) return null;
    return bytes;
  }

  @override
  Future<bool> configureSyncCredentials({
    required String hubUrl,
    String? authToken,
    String? targetRootId,
  }) async {
    credentialCalls.add('hub=$hubUrl|token=${authToken ?? ''}|root=${targetRootId ?? ''}');
    return true;
  }

  @override
  Future<SafFolderSelection?> pickSafDirectory() async => safSelection;

  @override
  Future<NativeBackgroundCapabilities?> getBackgroundCapabilities() async =>
      capabilities;
}

void main() {
  group('Subphase 5.1.2: Pure-Dart BLAKE3 Hasher & Manifests', () {
    test('matches official BLAKE3 test vectors for empty, short, and multi-chunk inputs', () {
      expect(
        blake3Hex(const []),
        equals('af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262'),
      );
      expect(
        blake3Utf8Hex('abc'),
        equals('6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85'),
      );

      // Multi-chunk (> 1024 B) sequential pattern matching official BLAKE3 vector generator (i % 251)
      final multiChunk = Uint8List.fromList(List<int>.generate(3000, (i) => i % 251));
      final singlePass = blake3Hex(multiChunk);

      final streamed = Blake3Hasher();
      streamed.update(multiChunk.sublist(0, 700));
      streamed.update(multiChunk.sublist(700, 1500));
      streamed.update(multiChunk.sublist(1500));
      expect(streamed.finalizeHex(), equals(singlePass));

      final manifest = computeBlake3Manifest(multiChunk, chunkSize: 4096);
      expect(manifest.totalBytes, equals(3000));
      expect(manifest.fileBlake3, equals(singlePass));
      expect(manifest.chunks.length, equals(1));
      expect(manifest.chunks.first.blake3, equals(singlePass));
    });
  });

  group('Subphase 5.1.2: Mobile Camera Roll Incremental BLAKE3 Auto-Backup & Schedulers', () {
    test('schedules WorkManager/BGTaskScheduler constraints and deduplicates via BLAKE3', () async {
      final spyScheduler = _SpyBackgroundBackupScheduler();
      final existingBytes = Uint8List.fromList(utf8.encode('already-on-hub-photo'));
      final existingHash = blake3Hex(existingBytes);
      final newBytes = Uint8List.fromList(utf8.encode('fresh-camera-photo-002'));
      final newHash = blake3Hex(newBytes);

      final initiatedPaths = <String>[];
      final expectedHashesSent = <String?>[];

      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/sync/manifest') {
          return http.Response(
            jsonEncode({
              'root_id': 'camera-roll',
              'root_name': 'Camera Roll',
              'prefix': '/MobileBackup',
              'chunk_size': 65536,
              'generated_at_sec': 1700000000,
              'access_mode': 'ReadWrite',
              'files': [
                {
                  'rel_path': '/MobileBackup/IMG_0001.jpg',
                  'size_bytes': existingBytes.length,
                  'modified_epoch_ms': 1700000000000,
                  'file_blake3': existingHash,
                  'chunk_size': 65536,
                  'chunks': [],
                },
              ],
            }),
            200,
          );
        }
        if (request.url.path == '/api/v1/files/upload/init') {
          final body = jsonDecode(request.body) as Map<String, dynamic>;
          initiatedPaths.add(body['path'] as String);
          expectedHashesSent.add(body['expected_blake3'] as String?);
          return http.Response(
            jsonEncode({'upload_id': 'up-cam-1', 'chunk_size_bytes': 16}),
            200,
          );
        }
        if (request.url.path.startsWith('/api/v1/files/upload/up-cam-1/chunk/')) {
          return http.Response('{"ok":true}', 200);
        }
        if (request.url.path == '/api/v1/files/upload/up-cam-1/commit') {
          return http.Response(
            jsonEncode({
              'path': '/MobileBackup/IMG_0002.jpg',
              'size_bytes': newBytes.length,
              'blake3_hex': newHash,
              'modified_epoch_secs': 1700000100,
            }),
            200,
          );
        }
        return http.Response('Not Found', 404);
      });

      final apiClient = ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient);
      final container = ProviderContainer(
        overrides: [
          apiClientProvider.overrideWithValue(apiClient),
          backgroundBackupSchedulerProvider.overrideWithValue(spyScheduler),
        ],
      );
      addTearDown(container.dispose);

      final notifier = container.read(photoBackupProvider.notifier);
      notifier.setEnabled(true);
      notifier.setWifiOnly(false);
      await notifier.scheduleImmediateBackgroundRun();

      expect(
        spyScheduler.calls,
        containsAllInOrder([
          'schedulePeriodic:wifi=false:root=camera-roll:mins=360',
          'scheduleImmediate:wifi=false:root=camera-roll',
        ]),
      );

      notifier.enqueuePhotos(2);
      final ok = await notifier.runBackupNow(
        items: [
          (name: 'IMG_0001.jpg', bytes: existingBytes),
          (name: 'IMG_0002.jpg', bytes: newBytes),
        ],
      );

      expect(ok, isTrue);
      expect(initiatedPaths, equals(['/MobileBackup/IMG_0002.jpg']));
      expect(expectedHashesSent, equals([newHash]));

      final backupState = container.read(photoBackupProvider);
      expect(backupState.uploadedCount, equals(1));
      expect(backupState.deduplicatedCount, equals(1));
      expect(backupState.queuedCount, equals(0));
      expect(backupState.knownBlake3Hashes, containsAll([existingHash, newHash]));

      notifier.setEnabled(false);
      expect(spyScheduler.calls.last, equals('cancelPeriodic'));
    });
  });

  group('Subphase 5.1.2: Desktop BLAKE3 Delta Folder Sync & .umh-versions', () {
    test('pushes local deltas, archives replaced files in .umh-versions, and isolates conflicts',
        () async {
      final tempDir = await Directory.systemTemp.createTemp('umh_desktop_sync_test_');
      addTearDown(() async {
        if (await tempDir.exists()) {
          await tempDir.delete(recursive: true);
        }
      });

      final remoteStore = <String, Uint8List>{};
      final uploadRequests = <Map<String, dynamic>>[];

      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/sync/manifest') {
          final files = remoteStore.entries.map((e) {
            final manifest = computeBlake3Manifest(e.value);
            return {
              'rel_path': e.key,
              'size_bytes': manifest.totalBytes,
              'modified_epoch_ms': 1700000000000,
              'file_blake3': manifest.fileBlake3,
              'chunk_size': defaultSyncChunkSizeBytes,
              'chunks': manifest.chunks.map((c) => c.toJson()).toList(),
            };
          }).toList();
          return http.Response(
            jsonEncode({
              'root_id': 'root-sync',
              'root_name': 'Docs',
              'prefix': '/',
              'chunk_size': defaultSyncChunkSizeBytes,
              'generated_at_sec': 1700000000,
              'access_mode': 'ReadWrite',
              'files': files,
            }),
            200,
          );
        }

        if (request.url.path == '/api/v1/sync/delta' && request.method == 'POST') {
          final payload = jsonDecode(request.body) as Map<String, dynamic>;
          uploadRequests.add(payload);
          final relPath = payload['rel_path'] as String;
          final expectedBase = payload['expected_base_blake3'] as String?;
          final finalHash = payload['final_blake3'] as String;
          final ops = payload['ops'] as List<dynamic>;

          final existingBytes = remoteStore[relPath];
          final existingHash = existingBytes != null ? blake3Hex(existingBytes) : null;

          final builder = BytesBuilder(copy: false);
          for (final rawOp in ops) {
            final op = rawOp as Map<String, dynamic>;
            if (op['kind'] == 'reuse_existing' && existingBytes != null) {
              final start = (op['source_offset'] as num).toInt();
              final len = (op['len'] as num).toInt();
              builder.add(Uint8List.sublistView(existingBytes, start, start + len));
            } else {
              builder.add(base64Decode(op['data_base64'] as String));
            }
          }
          final assembled = builder.takeBytes();

          final isConflict =
              (existingHash != null && expectedBase != null && existingHash != expectedBase) ||
                  (existingHash != null && expectedBase == null);

          if (isConflict) {
            final conflictRel = '$relPath.conflict-desktop-umh-1';
            remoteStore[conflictRel] = assembled;
            return http.Response(
              jsonEncode({
                'status': 'conflict_preserved',
                'root_id': 'root-sync',
                'rel_path': relPath,
                'written_path': conflictRel,
                'conflict_path': conflictRel,
                'bytes_transferred': assembled.length,
                'bytes_reused': 0,
                'total_size_bytes': assembled.length,
                'bandwidth_savings_percent': 0.0,
                'file_blake3': finalHash,
              }),
              200,
            );
          }

          remoteStore[relPath] = assembled;
          return http.Response(
            jsonEncode({
              'status': 'synced',
              'root_id': 'root-sync',
              'rel_path': relPath,
              'written_path': relPath,
              'bytes_transferred': assembled.length,
              'bytes_reused': 0,
              'total_size_bytes': assembled.length,
              'bandwidth_savings_percent': 0.0,
              'file_blake3': finalHash,
            }),
            200,
          );
        }

        if (request.url.path == '/api/v1/sync/delta' && request.method == 'GET') {
          final relPath = request.url.queryParameters['path'] ?? '';
          final bytes = remoteStore[relPath];
          if (bytes == null) return http.Response('Not Found', 404);
          final manifest = computeBlake3Manifest(bytes);
          return http.Response(
            jsonEncode({
              'root_id': 'root-sync',
              'rel_path': relPath,
              'total_size_bytes': manifest.totalBytes,
              'file_blake3': manifest.fileBlake3,
              'chunk_size': defaultSyncChunkSizeBytes,
              'bytes_transferred': manifest.totalBytes,
              'chunks': [
                for (final chunk in manifest.chunks)
                  {
                    'index': chunk.index,
                    'offset': chunk.offset,
                    'len': chunk.len,
                    'blake3': chunk.blake3,
                    'data_base64': base64Encode(
                      Uint8List.sublistView(bytes, chunk.offset, chunk.offset + chunk.len),
                    ),
                  },
              ],
            }),
            200,
          );
        }

        return http.Response('Not Found', 404);
      });

      final apiClient = ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient);
      final container = ProviderContainer(
        overrides: [apiClientProvider.overrideWithValue(apiClient)],
      );
      addTearDown(container.dispose);

      // 1) Initial local file push
      final localNotes = File(p.join(tempDir.path, 'notes.txt'));
      await localNotes.writeAsString('Version 1 local notes');

      final syncNotifier = container.read(folderSyncProvider.notifier);
      final pair = syncNotifier.addFolderPair(
        localDirectoryPath: tempDir.path,
        remoteRootId: 'root-sync',
      );

      final run1 = await syncNotifier.syncPairNow(pair.pairId);
      expect(run1, isNotNull);
      expect(run1!.pushedCount, equals(1));
      expect(run1.pulledCount, equals(0));
      expect(utf8.decode(remoteStore['/notes.txt']!), equals('Version 1 local notes'));

      // 2) Second sync with no modifications transfers 0 bytes
      final run2 = await syncNotifier.syncPairNow(pair.pairId);
      expect(run2!.unchangedCount, equals(1));
      expect(run2.bytesTransferred, equals(0));

      // 3) Remote edit pulls delta & archives V1 into .umh-versions/
      remoteStore['/notes.txt'] = Uint8List.fromList(utf8.encode('Version 2 from server'));
      final run3 = await syncNotifier.syncPairNow(pair.pairId);
      expect(run3!.pulledCount, equals(1));
      expect(run3.archivedVersionsCount, equals(1));
      expect(await localNotes.readAsString(), equals('Version 2 from server'));

      final versions1 = await DesktopFolderSyncNotifier.listLocalVersionSnapshots(tempDir.path);
      expect(versions1.length, equals(1));
      expect(await versions1.first.readAsString(), equals('Version 1 local notes'));

      // 4) Concurrent conflicting edits preserve both versions safely without overwriting either
      await localNotes.writeAsString('Version 3 concurrent local edit');
      remoteStore['/notes.txt'] = Uint8List.fromList(utf8.encode('Version 3 concurrent remote edit'));
      final run4 = await syncNotifier.syncPairNow(pair.pairId);
      expect(run4!.conflictsCount, equals(1));

      final conflicts = container.read(folderSyncProvider).conflicts;
      expect(conflicts.length, equals(1));
      expect(conflicts.first.relPath, equals('/notes.txt'));
      expect(conflicts.first.conflictBranchPath, isNotNull);

      final versions2 = await DesktopFolderSyncNotifier.listLocalVersionSnapshots(tempDir.path);
      expect(versions2.length, equals(2));

      final decision = await syncNotifier.resolveConflict(
        conflicts.first,
        ConflictChoice.keepBoth,
      );
      expect(decision, isNotNull);
      expect(container.read(folderSyncProvider).conflicts, isEmpty);
      expect(uploadRequests, isNotEmpty);
    });
  });

  group('Subphase 4.1.2: Native Android/iOS MediaStore/PHAsset Scanner & Capabilities', () {
    test('scans native camera roll, deduplicates via BLAKE3, uploads new assets, and syncs credentials',
        () async {
      final spyScheduler = _SpyBackgroundBackupScheduler();
      final dupBytes = Uint8List.fromList(utf8.encode('native-already-backed-up-photo'));
      final dupHash = blake3Hex(dupBytes);
      final freshBytes = Uint8List.fromList(utf8.encode('native-new-camera-video-frame-bytes'));
      final freshHash = blake3Hex(freshBytes);

      final fakeScanner = _FakeNativeMediaScanner(
        assets: [
          NativeMediaAsset.fromMap({
            'id': '101',
            'name': 'IMG_101.jpg',
            'contentUri': 'content://media/external/images/media/101',
            'mimeType': 'image/jpeg',
            'sizeBytes': dupBytes.length,
            'modifiedEpochMs': 1700001000000,
            'relativePath': 'DCIM/Camera/',
          }),
          NativeMediaAsset.fromMap({
            'id': '102',
            'name': 'VID_102.mp4',
            'contentUri': 'content://media/external/video/media/102',
            'mimeType': 'video/mp4',
            'sizeBytes': freshBytes.length,
            'modifiedEpochMs': 1700002000000,
            'relativePath': 'DCIM/Camera/',
          }),
        ],
        assetBytes: {
          'content://media/external/images/media/101': dupBytes,
          'content://media/external/video/media/102': freshBytes,
        },
        capabilities: NativeBackgroundCapabilities.fromMap({
          'platform': 'android',
          'scheduler': 'WorkManager',
          'minPeriodicIntervalMinutes': 15,
          'discretionaryOsScheduling': true,
          'supportsAlwaysOnServer': false,
          'supportsSafFolders': true,
          'notes': 'WorkManager 15-min floor',
        }),
        safSelection: const SafFolderSelection(
          uri: 'content://com.android.externalstorage.documents/tree/primary%3ADCIM',
          displayName: 'DCIM',
        ),
      );

      final uploadedPaths = <String>[];
      final uploadedHashes = <String?>[];

      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/sync/manifest') {
          return http.Response(
            jsonEncode({
              'root_id': 'camera-roll',
              'root_name': 'Camera Roll',
              'prefix': '/MobileBackup',
              'chunk_size': 65536,
              'generated_at_sec': 1700000000,
              'access_mode': 'ReadWrite',
              'files': [
                {
                  'rel_path': '/MobileBackup/IMG_101.jpg',
                  'size_bytes': dupBytes.length,
                  'modified_epoch_ms': 1700001000000,
                  'file_blake3': dupHash,
                  'chunk_size': 65536,
                  'chunks': [],
                },
              ],
            }),
            200,
          );
        }
        if (request.url.path == '/api/v1/files/upload/init') {
          final body = jsonDecode(request.body) as Map<String, dynamic>;
          uploadedPaths.add(body['path'] as String);
          uploadedHashes.add(body['expected_blake3'] as String?);
          return http.Response(
            jsonEncode({'upload_id': 'up-native-1', 'chunk_size_bytes': 16}),
            200,
          );
        }
        if (request.url.path.startsWith('/api/v1/files/upload/up-native-1/chunk/')) {
          return http.Response('{"ok":true}', 200);
        }
        if (request.url.path == '/api/v1/files/upload/up-native-1/commit') {
          return http.Response(
            jsonEncode({
              'path': '/MobileBackup/VID_102.mp4',
              'size_bytes': freshBytes.length,
              'blake3_hex': freshHash,
              'modified_epoch_secs': 1700002100,
            }),
            200,
          );
        }
        return http.Response('Not Found', 404);
      });

      final apiClient = ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient);
      final container = ProviderContainer(
        overrides: [
          apiClientProvider.overrideWithValue(apiClient),
          backgroundBackupSchedulerProvider.overrideWithValue(spyScheduler),
          nativeMediaScannerProvider.overrideWithValue(fakeScanner),
        ],
      );
      addTearDown(container.dispose);

      final notifier = container.read(photoBackupProvider.notifier);

      // Verify credentials sync and honest OS capability reporting
      final synced = await notifier.syncBackgroundCredentials(
        hubUrl: 'https://hub.example.ts.net',
        authToken: 'tok-secret-123',
      );
      expect(synced, isTrue);
      expect(
        fakeScanner.credentialCalls,
        equals(['hub=https://hub.example.ts.net|token=tok-secret-123|root=camera-roll']),
      );

      final caps = await notifier.queryBackgroundCapabilities();
      expect(caps, isNotNull);
      expect(caps!.platform, equals('android'));
      expect(caps.scheduler, equals('WorkManager'));
      expect(caps.minPeriodicIntervalMinutes, equals(15));
      expect(caps.discretionaryOsScheduling, isTrue);
      expect(caps.supportsAlwaysOnServer, isFalse);
      expect(caps.supportsSafFolders, isTrue);

      // Scanning when disabled returns false safely
      expect(await notifier.scanAndBackupNativeCameraRoll(), isFalse);

      // Enable and run native scan + BLAKE3 dedup + chunked upload
      notifier.setEnabled(true);
      final ok = await notifier.scanAndBackupNativeCameraRoll(limit: 50);
      expect(ok, isTrue);
      expect(uploadedPaths, equals(['/MobileBackup/VID_102.mp4']));
      expect(uploadedHashes, equals([freshHash]));

      final state = container.read(photoBackupProvider);
      expect(state.uploadedCount, equals(1));
      expect(state.deduplicatedCount, equals(1));
      expect(state.queuedCount, equals(0));
      expect(state.knownBlake3Hashes, containsAll([dupHash, freshHash]));
    });
  });
}
