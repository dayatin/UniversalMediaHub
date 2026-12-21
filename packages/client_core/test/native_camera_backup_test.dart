import 'dart:convert';
import 'package:client_core/client_core.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

class _NoopScheduler implements BackgroundBackupScheduler {
  @override
  Future<bool> cancelPeriodicBackup() async => true;

  @override
  Future<bool> scheduleImmediateBackup({
    required bool wifiOnly,
    required String targetRootId,
  }) async =>
      true;

  @override
  Future<bool> schedulePeriodicBackup({
    required bool wifiOnly,
    required String targetRootId,
    int intervalMinutes = 360,
  }) async =>
      true;
}

class _FakeNativeMediaScanner implements NativeMediaScanner {
  final List<NativeMediaAsset> assets;
  final Map<String, Uint8List> payloads;
  final List<Map<String, dynamic>> credentialCalls = [];
  final List<String> readCalls = [];

  _FakeNativeMediaScanner({
    required this.assets,
    required this.payloads,
  });

  @override
  Future<bool> configureSyncCredentials({
    required String hubUrl,
    String? authToken,
    String? targetRootId,
  }) async {
    credentialCalls.add({
      'hubUrl': hubUrl,
      'authToken': authToken,
      'targetRootId': targetRootId,
    });
    return true;
  }

  @override
  Future<NativeBackgroundCapabilities?> getBackgroundCapabilities() async {
    return const NativeBackgroundCapabilities(
      platform: 'android',
      scheduler: 'WorkManager',
      minPeriodicIntervalMinutes: 15,
      discretionaryOsScheduling: true,
      supportsAlwaysOnServer: false,
      supportsSafFolders: true,
      notes: 'WorkManager enforces 15m minimum periodic interval.',
    );
  }

  @override
  Future<SafFolderSelection?> pickSafDirectory() async {
    return const SafFolderSelection(
      uri: 'content://com.android.externalstorage.documents/tree/primary%3ADCIM',
      displayName: 'DCIM',
    );
  }

  @override
  Future<Uint8List?> readMediaAssetBytes(
    String contentUri, {
    int maxBytes = 128 * 1024 * 1024,
  }) async {
    readCalls.add(contentUri);
    return payloads[contentUri];
  }

  @override
  Future<List<NativeMediaAsset>> scanCameraRoll({
    int sinceEpochMs = 0,
    int limit = 100,
  }) async {
    return assets
        .where((a) => a.modifiedEpochMs >= sinceEpochMs)
        .take(limit)
        .toList();
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('Subphase 4.1.2: MethodChannelNativeMediaScanner contract', () {
    const channel = MethodChannel('com.umh.mobile/background_backup');

    tearDown(() {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, null);
    });

    test('invokes scanCameraRoll, readMediaAssetBytes, configureSyncCredentials, pickSafDirectory & capabilities', () async {
      final sampleBytes = Uint8List.fromList([10, 20, 30, 40]);
      final seenMethods = <String>[];

      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, (call) async {
        seenMethods.add(call.method);
        switch (call.method) {
          case 'scanCameraRoll':
            return [
              {
                'id': '42',
                'name': 'IMG_0042.jpg',
                'contentUri': 'content://media/external/images/media/42',
                'mimeType': 'image/jpeg',
                'sizeBytes': 4,
                'modifiedEpochMs': 1700000000000,
                'relativePath': 'DCIM/Camera/',
              }
            ];
          case 'readMediaAssetBytes':
            return sampleBytes;
          case 'configureSyncCredentials':
            return true;
          case 'pickSafDirectory':
            return {
              'uri': 'content://tree/primary%3APictures',
              'displayName': 'Pictures',
            };
          case 'getBackgroundCapabilities':
            return {
              'platform': 'ios',
              'scheduler': 'BGProcessingTask',
              'minPeriodicIntervalMinutes': 15,
              'discretionaryOsScheduling': true,
              'supportsAlwaysOnServer': false,
              'supportsSafFolders': true,
              'notes': 'Discretionary OS scheduling.',
            };
          default:
            return null;
        }
      });

      final scanner = MethodChannelNativeMediaScanner();
      final scanned = await scanner.scanCameraRoll(sinceEpochMs: 1000, limit: 10);
      expect(scanned, hasLength(1));
      expect(scanned.first.name, 'IMG_0042.jpg');
      expect(scanned.first.contentUri, 'content://media/external/images/media/42');

      final bytes = await scanner.readMediaAssetBytes(scanned.first.contentUri);
      expect(bytes, equals(sampleBytes));

      final credsOk = await scanner.configureSyncCredentials(
        hubUrl: 'https://hub.example.ts.net',
        authToken: 'tok_secret',
        targetRootId: 'camera-roll',
      );
      expect(credsOk, isTrue);

      final folder = await scanner.pickSafDirectory();
      expect(folder?.displayName, 'Pictures');

      final caps = await scanner.getBackgroundCapabilities();
      expect(caps?.platform, 'ios');
      expect(caps?.supportsAlwaysOnServer, isFalse);

      expect(
        seenMethods,
        containsAll([
          'scanCameraRoll',
          'readMediaAssetBytes',
          'configureSyncCredentials',
          'pickSafDirectory',
          'getBackgroundCapabilities',
        ]),
      );
    });
  });

  group('Subphase 4.1.2: PhotoBackupNotifier native camera-roll incremental BLAKE3 sync', () {
    test('scans native assets lazily, deduplicates via BLAKE3, and uploads new assets chunked', () async {
      final dupBytes = Uint8List.fromList(utf8.encode('duplicate-camera-photo'));
      final dupHash = blake3Hex(dupBytes);
      final freshBytes = Uint8List.fromList(utf8.encode('brand-new-camera-photo-2026'));
      final freshHash = blake3Hex(freshBytes);

      final fakeScanner = _FakeNativeMediaScanner(
        assets: const [
          NativeMediaAsset(
            id: '1',
            name: 'IMG_DUP.jpg',
            contentUri: 'content://media/1',
            mimeType: 'image/jpeg',
            sizeBytes: 22,
            modifiedEpochMs: 1700000001000,
          ),
          NativeMediaAsset(
            id: '2',
            name: 'IMG_FRESH.jpg',
            contentUri: 'content://media/2',
            mimeType: 'image/jpeg',
            sizeBytes: 27,
            modifiedEpochMs: 1700000002000,
          ),
        ],
        payloads: {
          'content://media/1': dupBytes,
          'content://media/2': freshBytes,
        },
      );

      final uploadedPaths = <String>[];
      final expectedHashes = <String?>[];
      var chunksReceived = 0;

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
                  'rel_path': '/MobileBackup/IMG_DUP.jpg',
                  'size_bytes': dupBytes.length,
                  'modified_epoch_ms': 1700000001000,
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
          expectedHashes.add(body['expected_blake3'] as String?);
          return http.Response(
            jsonEncode({'upload_id': 'up-native-1', 'chunk_size_bytes': 12}),
            200,
          );
        }
        if (request.url.path.startsWith('/api/v1/files/upload/up-native-1/chunk/')) {
          chunksReceived++;
          return http.Response('{"ok":true}', 200);
        }
        if (request.url.path == '/api/v1/files/upload/up-native-1/commit') {
          return http.Response(
            jsonEncode({
              'upload_id': 'up-native-1',
              'path': '/MobileBackup/IMG_FRESH.jpg',
              'size_bytes': freshBytes.length,
              'blake3_hex': freshHash,
            }),
            200,
          );
        }
        return http.Response('not found', 404);
      });

      final container = ProviderContainer(
        overrides: [
          apiClientProvider.overrideWithValue(
            ApiClient(baseUrl: 'https://hub.example.ts.net', httpClient: mockClient),
          ),
          backgroundBackupSchedulerProvider.overrideWithValue(_NoopScheduler()),
          nativeMediaScannerProvider.overrideWithValue(fakeScanner),
        ],
      );
      addTearDown(container.dispose);

      final notifier = container.read(photoBackupProvider.notifier);
      notifier.setEnabled(true);

      final credsSynced = await notifier.syncBackgroundCredentials(
        hubUrl: 'https://hub.example.ts.net',
        authToken: 'jwt-token-123',
      );
      expect(credsSynced, isTrue);
      expect(fakeScanner.credentialCalls, hasLength(1));

      final ok = await notifier.scanAndBackupNativeCameraRoll(limit: 50);
      expect(ok, isTrue);
      expect(uploadedPaths, equals(['/MobileBackup/IMG_FRESH.jpg']));
      expect(expectedHashes, equals([freshHash]));
      expect(chunksReceived, equals(3)); // 27 bytes / 12-byte chunks = 3 chunks
      expect(fakeScanner.readCalls, equals(['content://media/1', 'content://media/2']));

      final state = container.read(photoBackupProvider);
      expect(state.uploadedCount, equals(1));
      expect(state.deduplicatedCount, equals(1));
      expect(state.queuedCount, equals(0));
      expect(state.knownBlake3Hashes, containsAll([dupHash, freshHash]));

      final caps = await notifier.queryBackgroundCapabilities();
      expect(caps?.scheduler, equals('WorkManager'));
      expect(caps?.supportsAlwaysOnServer, isFalse);
    });
  });
}
