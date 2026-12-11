import 'package:client_core/client_core.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('normalizeServerUrl', () {
    test('defaults bare public or MagicDNS domains to https', () {
      expect(normalizeServerUrl('media.yourdomain.com'), 'https://media.yourdomain.com');
      expect(normalizeServerUrl('hub.tailnet.ts.net/'), 'https://hub.tailnet.ts.net');
      expect(normalizeServerUrl('  https://UMH.EXAMPLE.COM/  '), 'https://umh.example.com');
    });

    test('defaults localhost, LAN IPs, and Tailscale CGNAT IPs to http', () {
      expect(normalizeServerUrl('192.168.0.111:8080'), 'http://192.168.0.111:8080');
      expect(normalizeServerUrl('100.64.12.9:8080'), 'http://100.64.12.9:8080');
      expect(normalizeServerUrl('localhost:8080/'), 'http://localhost:8080');
      expect(normalizeServerUrl('umh-server.local:8080'), 'http://umh-server.local:8080');
    });

    test('rejects invalid URLs', () {
      expect(() => normalizeServerUrl('ftp://invalid.example.com'), throwsFormatException);
      expect(() => normalizeServerUrl('http://'), throwsFormatException);
    });
  });

  group('ServerConnectionNotifier persistence & ApiClient wiring', () {
    test('persists normalized domain across container restarts and updates ApiClient', () async {
      final cache = InMemoryOfflineCacheRepository();

      final container1 = ProviderContainer(
        overrides: [
          cacheRepositoryProvider.overrideWithValue(cache),
          serverProbeFnProvider.overrideWithValue(
            (uri) async => ServerProbeResult(
              isReachable: true,
              latencyMs: 14,
              message: 'Connected (14ms)',
            ),
          ),
        ],
      );
      addTearDown(container1.dispose);

      await container1.read(serverConnectionProvider.notifier).initialize();
      final savedOk = await container1
          .read(serverConnectionProvider.notifier)
          .saveServerUrl('media.example.org');

      expect(savedOk, isTrue);
      expect(container1.read(serverConnectionProvider).serverUrl, 'https://media.example.org');
      expect(container1.read(serverUrlProvider), 'https://media.example.org');
      expect(container1.read(apiClientProvider).currentBaseUrl, 'https://media.example.org');
      expect(container1.read(serverConnectionProvider).latencyMs, 14);

      // Recreate ProviderContainer sharing the same cache (simulating app restart).
      final container2 = ProviderContainer(
        overrides: [
          cacheRepositoryProvider.overrideWithValue(cache),
        ],
      );
      addTearDown(container2.dispose);

      final restored = await container2.read(serverConnectionProvider.notifier).initialize();
      expect(restored, 'https://media.example.org');
      expect(container2.read(serverConnectionProvider).serverUrl, 'https://media.example.org');
      expect(container2.read(apiClientProvider).currentBaseUrl, 'https://media.example.org');
    });

    test('maintains single ApiClient instance so tokens survive URL updates', () async {
      final cache = InMemoryOfflineCacheRepository();
      final container = ProviderContainer(
        overrides: [
          cacheRepositoryProvider.overrideWithValue(cache),
          serverProbeFnProvider.overrideWithValue(
            (_) async => const ServerProbeResult(isReachable: true, latencyMs: 8),
          ),
        ],
      );
      addTearDown(container.dispose);

      final clientBefore = container.read(apiClientProvider);
      clientBefore.setTokens(accessToken: 'jwt-1', refreshToken: 'ref-1');

      await container
          .read(serverConnectionProvider.notifier)
          .saveServerUrl('https://stream.example.com');

      final clientAfter = container.read(apiClientProvider);
      expect(identical(clientBefore, clientAfter), isTrue);
      expect(clientAfter.currentBaseUrl, 'https://stream.example.com');
      expect(clientAfter.accessToken, 'jwt-1');
    });
  });

  group('showServerConnectDialog', () {
    testWidgets('saves domain and reflects test probe result', (tester) async {
      final cache = InMemoryOfflineCacheRepository();
      await tester.pumpWidget(
        ProviderScope(
          overrides: [
            cacheRepositoryProvider.overrideWithValue(cache),
            serverProbeFnProvider.overrideWithValue(
              (uri) async => ServerProbeResult(
                isReachable: true,
                latencyMs: 9,
                message: 'Connected to ${uri.host} (9ms)',
              ),
            ),
          ],
          child: MaterialApp(
            home: Builder(
              builder: (context) => Scaffold(
                body: ElevatedButton(
                  onPressed: () => showServerConnectDialog(context),
                  child: const Text('Open Hub Dialog'),
                ),
              ),
            ),
          ),
        ),
      );

      await tester.tap(find.text('Open Hub Dialog'));
      await tester.pumpAndSettle();

      expect(find.text('Hub Domain & Sign In'), findsOneWidget);
      await tester.enterText(
        find.widgetWithText(TextField, 'Server Domain or URL'),
        'hub.example.net',
      );
      await tester.tap(find.text('Save & Test Domain'));
      await tester.pumpAndSettle();

      expect(find.text('Connected to hub.example.net (9ms)'), findsOneWidget);
      expect(await cache.getString(kServerUrlCacheKey), 'https://hub.example.net');
    });

    test('parseUmhConnectUri extracts persistent domain and Quick-Connect code', () {
      final parsed = parseUmhConnectUri(
        'umh://connect?url=https%3A%2F%2Fdaya.tail393c57.ts.net&code=abcd-2345',
      );
      expect(parsed.url, 'https://daya.tail393c57.ts.net');
      expect(parsed.code, 'ABCD-2345');

      final invalid = parseUmhConnectUri('https://media.example.com');
      expect(invalid.url, isNull);
      expect(invalid.code, isNull);
    });

    test('auto-discovers default Cloudflare Hub when no override exists and resets cleanly', () async {
      final cache = InMemoryOfflineCacheRepository();
      final container = ProviderContainer(
        overrides: [
          cacheRepositoryProvider.overrideWithValue(cache),
          cloudflareDiscoveryFnProvider.overrideWithValue(
            () async => 'https://cf-hub.yourdomain.com',
          ),
          serverProbeFnProvider.overrideWithValue(
            (_) async => const ServerProbeResult(isReachable: true, latencyMs: 11),
          ),
        ],
      );
      addTearDown(container.dispose);

      // 1. Fresh boot without saved override discovers Cloudflare default
      final initialUrl = await container.read(serverConnectionProvider.notifier).initialize();
      expect(initialUrl, 'https://cf-hub.yourdomain.com');
      expect(container.read(serverConnectionProvider).isUsingOverride, isFalse);

      // 2. Explicit user override persists and wins over discovery
      await container
          .read(serverConnectionProvider.notifier)
          .saveServerUrl('192.168.0.111:8080');
      expect(container.read(serverConnectionProvider).serverUrl, 'http://192.168.0.111:8080');
      expect(container.read(serverConnectionProvider).isUsingOverride, isTrue);

      // 3. Reset clears override and restores discovered default Cloudflare Hub
      await container.read(serverConnectionProvider.notifier).resetToDefault();
      expect(container.read(serverConnectionProvider).serverUrl, 'https://cf-hub.yourdomain.com');
      expect(container.read(serverConnectionProvider).isUsingOverride, isFalse);
    });
  });
}
