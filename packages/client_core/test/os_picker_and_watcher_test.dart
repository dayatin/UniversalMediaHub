import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'package:client_core/client_core.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:path/path.dart' as p;

class _FakeOsFilePicker implements OsFilePicker {
  final PickedOsFile? nextFile;
  final String? nextDirectory;

  const _FakeOsFilePicker({this.nextFile, this.nextDirectory});

  @override
  Future<PickedOsFile?> pickFile({int maxBytes = 128 * 1024 * 1024}) async =>
      nextFile;

  @override
  Future<String?> pickDirectory() async => nextDirectory;
}

void main() {
  group('Subphase 4.1.3: OsFilePicker & Desktop Directory.watch live sync', () {
    test('OsFilePicker provider returns real picked file bytes for upload', () async {
      final payload = Uint8List.fromList(utf8.encode('picked-from-os-dialog'));
      final container = ProviderContainer(
        overrides: [
          osFilePickerProvider.overrideWithValue(
            _FakeOsFilePicker(
              nextFile: PickedOsFile(
                name: 'report.pdf',
                bytes: payload,
                localPath: '/tmp/report.pdf',
                mimeType: 'application/pdf',
              ),
              nextDirectory: '/tmp/sync-root',
            ),
          ),
        ],
      );
      addTearDown(container.dispose);

      final picker = container.read(osFilePickerProvider);
      final file = await picker.pickFile();
      expect(file?.name, equals('report.pdf'));
      expect(file?.bytes, equals(payload));
      expect(await picker.pickDirectory(), equals('/tmp/sync-root'));
    });

    test('DesktopFolderSyncNotifier watches Directory.watch live changes and triggers debounced delta push', () async {
      final tempDir = await Directory.systemTemp.createTemp('umh_watch_test_');
      addTearDown(() async {
        if (await tempDir.exists()) {
          await tempDir.delete(recursive: true);
        }
      });

      final pushedPaths = <String>[];
      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/sync/manifest') {
          return http.Response(
            jsonEncode({
              'root_id': 'root_desktop',
              'root_name': 'Desktop',
              'prefix': '/',
              'chunk_size': 65536,
              'generated_at_sec': 1700000000,
              'access_mode': 'ReadWrite',
              'files': [],
            }),
            200,
          );
        }
        if (request.url.path == '/api/v1/sync/delta' && request.method == 'POST') {
          final body = jsonDecode(request.body) as Map<String, dynamic>;
          pushedPaths.add(body['rel_path'] as String);
          return http.Response(
            jsonEncode({
              'status': 'applied',
              'rel_path': body['rel_path'],
              'file_blake3': body['final_blake3'],
              'bytes_transferred': body['total_size_bytes'],
              'bytes_reused': 0,
            }),
            200,
          );
        }
        return http.Response('not found', 404);
      });

      final container = ProviderContainer(
        overrides: [
          apiClientProvider.overrideWithValue(
            ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient),
          ),
        ],
      );
      addTearDown(container.dispose);

      final notifier = container.read(folderSyncProvider.notifier);
      notifier.watchDebounceDuration = const Duration(milliseconds: 120);

      final pair = notifier.addFolderPair(
        localDirectoryPath: tempDir.path,
        remoteRootId: 'root_desktop',
        watchLive: true,
      );
      expect(container.read(folderSyncProvider).activeWatcherCount, equals(1));

      // Write a real file inside the watched directory; debounced watcher should auto-sync it.
      final newFile = File(p.join(tempDir.path, 'live_note.txt'));
      await newFile.writeAsString('auto-synced via Directory.watch');

      // Wait up to 3s for OS filesystem event + 120ms debounce + mock HTTP sync.
      final deadline = DateTime.now().add(const Duration(seconds: 3));
      while (pushedPaths.isEmpty && DateTime.now().isBefore(deadline)) {
        await Future<void>.delayed(const Duration(milliseconds: 80));
      }

      expect(pushedPaths, contains('/live_note.txt'));

      // Removing the pair tears down the watcher cleanly.
      notifier.removeFolderPair(pair.pairId);
      expect(container.read(folderSyncProvider).activeWatcherCount, equals(0));
    });
  });
}
