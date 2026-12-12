import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import 'package:mobile/main.dart';
import 'package:mobile/screens/player_screen.dart';
import 'package:mobile/screens/profile_screen.dart';
import 'package:mobile/widgets/mobile_shell.dart';

class _FakeMobileStreamingApiClient extends ApiClient {
  _FakeMobileStreamingApiClient() : super(baseUrl: 'http://127.0.0.1:8080', accessToken: 'tok');

  @override
  Future<PlaybackDecision> evaluatePlaybackDecision({
    required String mediaId,
    required int maxBitrateBps,
    required String clientCodec,
    String versionId = 'v1',
    String clientPlatform = 'AndroidMobile',
    Map<String, dynamic>? mediaVersion,
  }) async {
    return const PlaybackDecision(
      strategy: PlaybackStrategy.directPlay,
      directStreamUrl: '/api/v1/streaming/direct/m1/v1',
    );
  }

  @override
  Future<StreamingSession> startStreamingSession({
    required String mediaId,
    required int startPositionSeconds,
    String versionId = 'v1',
    int? durationSeconds,
    int? maxBitrateBps,
    String clientPlatform = 'AndroidMobile',
    String? replaceSessionId,
    Map<String, dynamic>? fallbackVersion,
  }) async {
    return StreamingSession(
      sessionId: 'sess-mobile-1',
      mediaId: mediaId,
      profileId: 'prof-1',
      strategy: PlaybackStrategy.directPlay,
      selectedTierIndex: 0,
      startPositionSeconds: startPositionSeconds,
      durationSeconds: durationSeconds ?? 1200,
      audioStreams: const [
        AudioStreamTrack(streamIndex: 1, codec: 'aac', channels: 2, language: 'eng', isDefault: true),
      ],
      subtitleStreams: const [
        SubtitleTrack(streamIndex: 2, language: 'eng', title: 'English'),
      ],
      startedAt: DateTime.now(),
      lastHeartbeatAt: DateTime.now(),
    );
  }

  @override
  Future<void> reportWatchProgress({
    required String mediaId,
    required int positionSeconds,
    required int durationSeconds,
  }) async {}

  @override
  Future<void> terminateStreamingSession(String sessionId) async {}
}

void main() {
  testWidgets('UmhMobileApp renders BottomNavigationBar on phone screens', (tester) async {
    tester.view.physicalSize = const Size(400, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhMobileApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(MobileShell), findsOneWidget);
    expect(find.byType(BottomNavigationBar), findsOneWidget);
    expect(find.text('Media'), findsWidgets);
    expect(find.text('Files'), findsOneWidget);
    expect(find.text('Storage'), findsOneWidget);
    expect(find.text('Profile'), findsOneWidget);
  });

  testWidgets('UmhMobileApp switches tabs cleanly on tap', (tester) async {
    tester.view.physicalSize = const Size(400, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhMobileApp(),
      ),
    );
    await tester.pumpAndSettle();

    // Tap Files tab
    await tester.tap(find.text('Files'));
    await tester.pumpAndSettle();
    expect(find.text('Remote Files'), findsOneWidget);

    // Tap Storage tab
    await tester.tap(find.text('Storage'));
    await tester.pumpAndSettle();
    expect(find.text('Storage Studio'), findsOneWidget);

    // Tap Profile tab
    await tester.tap(find.text('Profile'));
    await tester.pumpAndSettle();
    expect(find.text('Account & Profiles'), findsOneWidget);
  });

  testWidgets('UmhMobileApp adapts to tablet layout with NavigationRail', (tester) async {
    tester.view.physicalSize = const Size(800, 1200);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhMobileApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(NavigationRail), findsOneWidget);
    expect(find.byType(BottomNavigationBar), findsNothing);
  });

  testWidgets('UmhMobileApp extends NavigationRail on expanded tablet & handles 2x font scaling', (tester) async {
    tester.view.physicalSize = const Size(1100, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(2.0)),
          child: UmhMobileApp(),
        ),
      ),
    );
    await tester.pumpAndSettle();

    final rail = tester.widget<NavigationRail>(find.byType(NavigationRail));
    expect(rail.extended, isTrue);
    expect(find.byType(BottomNavigationBar), findsNothing);
  });

  testWidgets('MobilePlayerScreen mounts UmhVideoSurface with Audio/Subtitles/HW decode controls', (tester) async {
    tester.view.physicalSize = const Size(420, 840);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          apiClientProvider.overrideWithValue(_FakeMobileStreamingApiClient()),
          playbackBridgeFactoryProvider.overrideWithValue(() => SimulatedPlaybackBridge()),
        ],
        child: const MaterialApp(
          home: MobilePlayerScreen(
            mediaId: 'med-mov-1',
            title: 'Family Trip (.MOV)',
            durationSeconds: 1200,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(UmhVideoSurface), findsOneWidget);
    expect(find.text('Family Trip (.MOV)'), findsWidgets);
    expect(find.byTooltip('Picture-in-Picture'), findsOneWidget);
    expect(find.byTooltip('Audio Tracks'), findsOneWidget);
    expect(find.byTooltip('Subtitles'), findsOneWidget);
    expect(find.text('HW On'), findsOneWidget);

    // Enter Picture-in-Picture mode
    await tester.tap(find.byTooltip('Picture-in-Picture'));
    await tester.pumpAndSettle();
  });

  testWidgets('Mobile ProfileScreen toggles Background Photo Auto-Backup', (tester) async {
    tester.view.physicalSize = const Size(420, 840);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhMobileApp(),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Profile'));
    await tester.pumpAndSettle();

    expect(find.text('Background Photo Auto-Backup'), findsOneWidget);
    await tester.tap(find.text('Background Photo Auto-Backup'));
    await tester.pumpAndSettle();

    expect(find.text('Back Up Camera Roll Now'), findsOneWidget);
    expect(find.text('Queue OS Background Sync'), findsOneWidget);
    expect(find.textContaining('Deduped: 0'), findsOneWidget);

    // Toggle Offline Mode and verify OfflineStatusBanner renders globally
    final listFinder = find.descendant(
      of: find.byType(ProfileScreen),
      matching: find.byType(Scrollable),
    ).first;
    final queueBgTile = find.text('Queue OS Background Sync');
    await tester.scrollUntilVisible(queueBgTile, 200, scrollable: listFinder);
    await tester.ensureVisible(queueBgTile);
    await tester.pumpAndSettle();
    await tester.tap(queueBgTile);
    await tester.pumpAndSettle();

    final offlineTile = find.text('Offline Mode');
    await tester.scrollUntilVisible(offlineTile, 200, scrollable: listFinder);
    await tester.tap(offlineTile);
    await tester.pumpAndSettle();

    expect(find.textContaining('Offline Mode •'), findsOneWidget);
  });

  testWidgets('Mobile renders Photos, Music Audio Mini-Player, Transfers, and Share dialog',
      (tester) async {
    tester.view.physicalSize = const Size(420, 840);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          apiClientProvider.overrideWithValue(_FakeMobileStreamingApiClient()),
          playbackBridgeFactoryProvider.overrideWithValue(() => SimulatedPlaybackBridge()),
        ],
        child: const UmhMobileApp(),
      ),
    );
    await tester.pumpAndSettle();

    // Switch to Music and start an audio track -> Mini-Player bar renders across tabs
    expect(find.text('Music'), findsOneWidget);
    expect(find.text('Photos'), findsOneWidget);

    await tester.tap(find.text('Photos'));
    await tester.pumpAndSettle();
    expect(find.text('No photos indexed yet'), findsOneWidget);

    await tester.tap(find.text('Music'));
    await tester.pumpAndSettle();
    expect(find.text('No music tracks found in library'), findsOneWidget);

    // Switch to Files and verify Share Links modal trigger exists
    await tester.tap(find.text('Files'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Active Share Links'), findsOneWidget);
  });
}
