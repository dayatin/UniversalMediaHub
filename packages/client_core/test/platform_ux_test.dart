import 'dart:convert';
import 'dart:typed_data';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:client_core/client_core.dart';

class _SpyWindowTrayBridge implements DesktopWindowTrayBridge {
  final List<String> calls = [];

  @override
  Future<void> minimize() async => calls.add('minimize');

  @override
  Future<void> toggleMaximize(bool maximized) async =>
      calls.add(maximized ? 'maximize' : 'unmaximize');

  @override
  Future<void> setFullscreen(bool fullscreen) async =>
      calls.add('fullscreen:$fullscreen');

  @override
  Future<void> hideToTray() async => calls.add('hideToTray');

  @override
  Future<void> showFromTray() async => calls.add('showFromTray');

  @override
  Future<void> requestQuit() async => calls.add('quit');
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('Subphase 6.1.2 Platform Controllers', () {
    test('DesktopWindowTrayNotifier manages minimize-to-tray, maximize, fullscreen & close behavior', () async {
      final spy = _SpyWindowTrayBridge();
      final container = ProviderContainer(
        overrides: [
          desktopWindowTrayBridgeProvider.overrideWithValue(spy),
        ],
      );
      addTearDown(container.dispose);

      final notifier = container.read(desktopWindowTrayProvider.notifier);

      await notifier.toggleMaximize();
      expect(container.read(desktopWindowTrayProvider).isMaximized, isTrue);

      await notifier.toggleFullscreen();
      expect(container.read(desktopWindowTrayProvider).isFullscreen, isTrue);

      // Default minimizeToTrayOnClose == true -> hides to tray instead of quitting
      await notifier.handleClosePressed();
      expect(container.read(desktopWindowTrayProvider).isMinimizedToTray, isTrue);

      await notifier.restoreFromTray();
      expect(container.read(desktopWindowTrayProvider).isMinimizedToTray, isFalse);

      // Turning off minimizeToTrayOnClose triggers quit on close
      notifier.setMinimizeToTrayOnClose(false);
      await notifier.handleClosePressed();

      expect(
        spy.calls,
        equals(['maximize', 'fullscreen:true', 'hideToTray', 'showFromTray', 'quit']),
      );
    });

    test('PhotoBackupNotifier toggles settings and uploads queued camera roll items', () async {
      var committed = false;
      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/files/upload/init') {
          return http.Response(
            jsonEncode({'upload_id': 'up-1', 'chunk_size_bytes': 1024}),
            200,
          );
        } else if (request.url.path == '/api/v1/files/upload/up-1/chunk/0') {
          return http.Response('{"ok":true}', 200);
        } else if (request.url.path == '/api/v1/files/upload/up-1/commit') {
          committed = true;
          return http.Response(
            jsonEncode({'committed': true, 'blake3_hash': 'abc123', 'total_bytes': 4}),
            200,
          );
        }
        return http.Response('Not Found', 404);
      });

      final apiClient = ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient);
      final container = ProviderContainer(
        overrides: [
          apiClientProvider.overrideWithValue(apiClient),
        ],
      );
      addTearDown(container.dispose);

      final notifier = container.read(photoBackupProvider.notifier);
      expect(container.read(photoBackupProvider).enabled, isFalse);

      notifier.setEnabled(true);
      notifier.setWifiOnly(false);
      notifier.enqueuePhotos(1);
      expect(container.read(photoBackupProvider).enabled, isTrue);
      expect(container.read(photoBackupProvider).wifiOnly, isFalse);
      expect(container.read(photoBackupProvider).queuedCount, equals(1));

      final ok = await notifier.runBackupNow(
        items: [(name: 'IMG_001.jpg', bytes: Uint8List.fromList([1, 2, 3, 4]))],
      );
      expect(ok, isTrue);
      expect(committed, isTrue);
      expect(container.read(photoBackupProvider).uploadedCount, equals(1));
      expect(container.read(photoBackupProvider).queuedCount, equals(0));
    });

    test('MethodChannelPipPlatformChannel safely falls back in headless tests', () async {
      final pip = PipController(channel: MethodChannelPipPlatformChannel());
      expect(await pip.isSupported(), isTrue);
      final entered = await pip.enterPip();
      expect(entered, isTrue);
      expect(pip.status, equals(PipStatus.active));
      await pip.exitPip();
      expect(pip.status, equals(PipStatus.available));
      pip.dispose();
    });
  });
}
