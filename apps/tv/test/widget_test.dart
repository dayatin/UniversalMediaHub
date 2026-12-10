import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import 'package:tv/main.dart';
import 'package:tv/screens/tv_home_screen.dart';
import 'package:tv/screens/tv_player_screen.dart';
import 'package:tv/widgets/tv_hero_spotlight.dart';
import 'package:tv/widgets/dpad_focus_builder.dart';

class _FakeTvStreamingApiClient extends ApiClient {
  _FakeTvStreamingApiClient() : super(baseUrl: 'http://127.0.0.1:8080', accessToken: 'tok');

  @override
  Future<PlaybackDecision> evaluatePlaybackDecision({
    required String mediaId,
    required int maxBitrateBps,
    required String clientCodec,
    String versionId = 'v1',
    String clientPlatform = 'AndroidTvMedia3',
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
    String clientPlatform = 'AndroidTvMedia3',
    String? replaceSessionId,
    Map<String, dynamic>? fallbackVersion,
  }) async {
    return StreamingSession(
      sessionId: 'sess-tv-1',
      mediaId: mediaId,
      profileId: 'prof-1',
      strategy: PlaybackStrategy.directPlay,
      selectedTierIndex: 0,
      startPositionSeconds: startPositionSeconds,
      durationSeconds: durationSeconds ?? 2400,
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

  @override
  Future<List<Movie>> getMovies({String? genre, String? search}) async {
    return [
      Movie(
        id: 'mv-1',
        title: 'Dune: Part Two',
        releaseYear: 2024,
        overview: 'Paul Atreides unites with Chani and the Fremen.',
        durationSeconds: 9960,
        genres: const ['Sci-Fi', 'Adventure'],
        resolution: '2160p',
        isHdr: true,
        createdAt: DateTime(2025, 1, 1),
      ),
    ];
  }

  @override
  Future<List<Series>> getSeries({String? genre, String? search}) async {
    return [
      Series(
        id: 'sr-1',
        title: 'Andor',
        firstAirYear: 2022,
        genres: const ['Sci-Fi'],
        seasonsCount: 2,
        createdAt: DateTime(2025, 1, 1),
      ),
    ];
  }

  @override
  Future<List<ContinueWatchingItem>> getContinueWatching() async => [];

  @override
  Future<List<NextUpItem>> getNextUp() async => [];
}

void main() {
  testWidgets('UmhTvApp renders 10-foot TV home screen and spotlight', (tester) async {
    tester.view.physicalSize = const Size(1920, 1080);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhTvApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(TvHomeScreen), findsOneWidget);
    expect(find.byType(TvHeroSpotlight), findsOneWidget);
    expect(find.byType(FocusTraversalGroup), findsWidgets);
  });

  testWidgets('DPadFocusBuilder handles focus and selection key events', (tester) async {
    bool selected = false;

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: DPadFocusBuilder(
            autoFocus: true,
            onSelect: () => selected = true,
            builder: (context, isFocused) {
              return Text(isFocused ? 'Focused' : 'Unfocused');
            },
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Focused'), findsOneWidget);

    // Send D-pad Center / Select key
    await tester.sendKeyEvent(LogicalKeyboardKey.select);
    await tester.pumpAndSettle();
    expect(selected, isTrue);

    // Send Enter key
    selected = false;
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await tester.pumpAndSettle();
    expect(selected, isTrue);
  });

  testWidgets('UmhTvApp scales cleanly on 720p displays and honors reduced-motion preference', (tester) async {
    tester.view.physicalSize = const Size(1280, 720);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: MediaQuery(
          data: MediaQueryData(disableAnimations: true),
          child: UmhTvApp(),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(TvHomeScreen), findsOneWidget);
    expect(find.text('Refresh Library'), findsOneWidget);
  });

  testWidgets('TvPlayerScreen mounts UmhVideoSurface with D-pad seek & HW toggle', (tester) async {
    tester.view.physicalSize = const Size(1920, 1080);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          apiClientProvider.overrideWithValue(_FakeTvStreamingApiClient()),
          playbackBridgeFactoryProvider.overrideWithValue(() => SimulatedPlaybackBridge()),
        ],
        child: const MaterialApp(
          home: TvPlayerScreen(
            mediaId: 'med-tv-1',
            title: 'Planet Earth III (4K MKV)',
            durationSeconds: 2400,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(UmhVideoSurface), findsOneWidget);
    expect(find.text('Planet Earth III (4K MKV)'), findsWidgets);
    expect(find.byTooltip('Toggle Hardware Decode'), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pumpAndSettle();
    expect(find.text('0:10'), findsOneWidget);

    // Hardware media remote keys
    await tester.sendKeyEvent(LogicalKeyboardKey.mediaFastForward);
    await tester.pumpAndSettle();
    expect(find.text('0:20'), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.mediaRewind);
    await tester.pumpAndSettle();
    expect(find.text('0:10'), findsOneWidget);
  });

  testWidgets('TvHomeScreen supports leanback category rail filtering and hero info modal', (tester) async {
    tester.view.physicalSize = const Size(1920, 1080);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          apiClientProvider.overrideWithValue(_FakeTvStreamingApiClient()),
        ],
        child: const UmhTvApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Featured Movies'), findsOneWidget);
    expect(find.text('Popular TV Series'), findsOneWidget);
    expect(find.text('More Info'), findsOneWidget);

    await tester.tap(find.text('More Info'));
    await tester.pumpAndSettle();
    expect(find.text('Close'), findsOneWidget);
    expect(find.text('Paul Atreides unites with Chani and the Fremen.'), findsNWidgets(2));
    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();

    await tester.tap(find.text('Movies'));
    await tester.pumpAndSettle();
    expect(find.text('Featured Movies'), findsOneWidget);
    expect(find.text('Popular TV Series'), findsNothing);

    await tester.tap(find.text('TV Shows'));
    await tester.pumpAndSettle();
    expect(find.text('Featured Movies'), findsNothing);
    expect(find.text('Popular TV Series'), findsOneWidget);
  });
}
