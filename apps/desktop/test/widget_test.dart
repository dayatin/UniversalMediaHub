import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import 'package:desktop/main.dart';
import 'package:desktop/screens/desktop_player_screen.dart';
import 'package:desktop/screens/desktop_settings_view.dart';
import 'package:desktop/widgets/desktop_shell.dart';
import 'package:desktop/widgets/custom_titlebar.dart';
import 'package:desktop/widgets/desktop_sidebar.dart';

class _FakeStreamingApiClient extends ApiClient {
  _FakeStreamingApiClient() : super(baseUrl: 'http://127.0.0.1:8080', accessToken: 'tok');

  @override
  Future<PlaybackDecision> evaluatePlaybackDecision({
    required String mediaId,
    required int maxBitrateBps,
    required String clientCodec,
    String versionId = 'v1',
    String clientPlatform = 'DesktopMpv',
    Map<String, dynamic>? mediaVersion,
  }) async {
    return const PlaybackDecision(
      strategy: PlaybackStrategy.directPlay,
      directStreamUrl: '/api/v1/streaming/direct/m1/v1',
      subtitles: [
        SubtitleTrack(streamIndex: 2, language: 'eng', title: 'English'),
      ],
    );
  }

  @override
  Future<StreamingSession> startStreamingSession({
    required String mediaId,
    required int startPositionSeconds,
    String versionId = 'v1',
    int? durationSeconds,
    int? maxBitrateBps,
    String clientPlatform = 'DesktopMpv',
    String? replaceSessionId,
    Map<String, dynamic>? fallbackVersion,
  }) async {
    return StreamingSession(
      sessionId: 'sess-desktop-1',
      mediaId: mediaId,
      profileId: 'prof-1',
      strategy: PlaybackStrategy.directPlay,
      selectedTierIndex: 0,
      startPositionSeconds: startPositionSeconds,
      durationSeconds: durationSeconds ?? 1800,
      directStreamUrl: '/api/v1/streaming/direct/$mediaId/$versionId',
      audioStreams: const [
        AudioStreamTrack(streamIndex: 1, codec: 'hevc_aac', channels: 2, language: 'eng', isDefault: true),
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
  testWidgets('UmhDesktopApp renders CustomTitlebar and DesktopSidebar', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(DesktopShell), findsOneWidget);
    expect(find.byType(CustomTitlebar), findsOneWidget);
    expect(find.text('Universal Media Hub'), findsOneWidget);
    expect(find.text('Direct LAN'), findsOneWidget);

    expect(find.byType(DesktopSidebar), findsOneWidget);
    expect(find.text('Media Library'), findsWidgets);
    expect(find.text('Remote Files'), findsOneWidget);
    expect(find.text('Storage Studio'), findsOneWidget);
    expect(find.text('Settings'), findsOneWidget);
  });

  testWidgets('UmhDesktopApp switches desktop views on sidebar click', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    // Click Remote Files
    await tester.tap(find.text('Remote Files'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Go to parent directory'), findsOneWidget);

    // Click Storage Studio
    await tester.tap(find.text('Storage Studio'));
    await tester.pumpAndSettle();
    expect(find.text('Enrolled Storage Roots'), findsOneWidget);

    // Click Settings
    await tester.tap(find.text('Settings'));
    await tester.pumpAndSettle();
    expect(find.text('Settings & Network Diagnostics'), findsOneWidget);
    expect(find.text('Desktop Keyboard Shortcuts'), findsOneWidget);
  });

  testWidgets('DesktopSidebar toggles expansion on button tap', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byTooltip('Collapse Sidebar'), findsOneWidget);
    await tester.tap(find.byTooltip('Collapse Sidebar'));
    await tester.pumpAndSettle();

    expect(find.byTooltip('Expand Sidebar'), findsOneWidget);
  });

  testWidgets('UmhDesktopApp adapts to compact split-window and keyboard Ctrl+4 navigation', (tester) async {
    tester.view.physicalSize = const Size(520, 760);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    // Compact window switches left sidebar to bottom NavigationBar
    expect(find.byType(NavigationBar), findsOneWidget);
    expect(find.byType(DesktopSidebar), findsNothing);

    // Ctrl+4 navigates via keyboard directly to the Diagnostics / Hub view
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.digit4);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();

    expect(find.text('Platform, Architecture & Quick Hub'), findsOneWidget);
  });

  testWidgets('DesktopPlayerScreen renders UmhVideoSurface, telemetry, and track pickers', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          apiClientProvider.overrideWithValue(_FakeStreamingApiClient()),
          playbackBridgeFactoryProvider.overrideWithValue(() => SimulatedPlaybackBridge()),
        ],
        child: const MaterialApp(
          home: DesktopPlayerScreen(
            mediaId: 'med-mkv-4k',
            title: 'Blade Runner 2049 (4K HEVC MKV)',
            durationSeconds: 1800,
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.byType(UmhVideoSurface), findsOneWidget);
    expect(find.text('Blade Runner 2049 (4K HEVC MKV)'), findsWidgets);
    expect(find.byTooltip('Audio Tracks'), findsOneWidget);
    expect(find.byTooltip('Subtitles'), findsOneWidget);
    expect(find.byTooltip('Quality & Speed'), findsOneWidget);
    expect(find.text('DirectPlay • SW'), findsWidgets);

    await tester.tap(find.byTooltip('Audio Tracks'));
    await tester.pumpAndSettle();
    expect(find.text('Audio Tracks'), findsOneWidget);
  });

  testWidgets('DesktopShell supports tray minimize/restore, maximize toggle, and Ctrl+B sidebar shortcut', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    // Maximize toggle changes tooltip from Maximize -> Restore
    expect(find.byTooltip('Maximize'), findsOneWidget);
    await tester.tap(find.byTooltip('Maximize'));
    await tester.pumpAndSettle();
    expect(find.byTooltip('Restore'), findsOneWidget);

    // Close minimizes to System Tray when preference is enabled
    await tester.tap(find.byTooltip('Close'));
    await tester.pumpAndSettle();
    expect(find.text('Restore Window'), findsOneWidget);

    await tester.tap(find.text('Restore Window'));
    await tester.pumpAndSettle();
    expect(find.text('Restore Window'), findsNothing);

    // Ctrl+B collapses DesktopSidebar
    expect(find.byTooltip('Collapse Sidebar'), findsOneWidget);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyB);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await tester.pumpAndSettle();
    expect(find.byTooltip('Expand Sidebar'), findsOneWidget);
  });

  testWidgets('DesktopSettingsView toggles Offline / Airplane Mode and renders OfflineStatusBanner', (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      const ProviderScope(
        child: UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Settings'));
    await tester.pumpAndSettle();

    final listFinder = find.descendant(
      of: find.byType(DesktopSettingsView),
      matching: find.byType(Scrollable),
    ).first;
    final offlineSwitch = find.text('Offline / Airplane Mode');
    await tester.scrollUntilVisible(offlineSwitch, 200, scrollable: listFinder);
    expect(offlineSwitch, findsOneWidget);
    await tester.tap(offlineSwitch);
    await tester.pumpAndSettle();

    expect(find.textContaining('Offline Mode'), findsOneWidget);

    // Subphase 5.1.2: Verify BLAKE3 Folder Sync & .umh-versions card & Add Sync Folder dialog
    final syncHeader = find.text('BLAKE3 Folder Sync & .umh-versions');
    await tester.scrollUntilVisible(syncHeader, 200, scrollable: listFinder);
    expect(syncHeader, findsOneWidget);
    expect(find.text('Add Sync Folder'), findsOneWidget);

    await tester.tap(find.text('Add Sync Folder'));
    await tester.pumpAndSettle();
    expect(find.text('Add BLAKE3 Folder Sync Pair'), findsOneWidget);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
  });

  testWidgets('Desktop exposes Photos, Music Audio Mini-Player, and File Transfers/Shares parity',
      (tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          apiClientProvider.overrideWithValue(_FakeStreamingApiClient()),
          playbackBridgeFactoryProvider.overrideWithValue(() => SimulatedPlaybackBridge()),
        ],
        child: const UmhDesktopApp(),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('Music'), findsOneWidget);
    expect(find.text('Photos'), findsOneWidget);

    await tester.tap(find.text('Music'));
    await tester.pumpAndSettle();
    expect(find.text('No music tracks found in library'), findsOneWidget);

    await tester.tap(find.text('Photos'));
    await tester.pumpAndSettle();
    expect(find.text('No photos indexed yet'), findsOneWidget);

    // Start playing a track through audioPlayerProvider -> persistent mini-player bar visible even on Files view
    final elem = tester.element(find.byType(DesktopShell));
    final container = ProviderScope.containerOf(elem);
    container.read(audioPlayerProvider.notifier).playTrack(
          const AudioTrack(
            id: 'trk-desk',
            title: 'Desktop Synth',
            artist: 'UMH Band',
            album: 'Parity',
            trackNumber: 1,
            durationSeconds: 180,
          ),
        );
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('Desktop Synth'), findsOneWidget);

    await tester.tap(find.text('Remote Files'));
    await tester.pump(const Duration(milliseconds: 100));
    await tester.pump(const Duration(milliseconds: 100));
    expect(find.byTooltip('Active Share Links'), findsOneWidget);
    expect(find.text('Desktop Synth'), findsOneWidget);

    container.read(audioPlayerProvider.notifier).stop();
    await tester.pump(const Duration(milliseconds: 100));
  });
}
