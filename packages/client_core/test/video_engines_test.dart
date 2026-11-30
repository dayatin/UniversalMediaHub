import 'dart:typed_data';
import 'package:flutter_test/flutter_test.dart';
import 'package:client_core/client_core.dart';

void main() {
  group('Media3PlaybackBridge', () {
    test('Initializes texture, loads source, and inspects hardware diagnostics', () async {
      final bridge = Media3PlaybackBridge();
      await bridge.initialize();
      expect(bridge.textureId, isNotNull);

      await bridge.loadSource('http://127.0.0.1:8080/stream.m3u8', startPositionSeconds: 15);
      expect(bridge.currentStatus, equals(PlaybackStatus.ready));

      await bridge.play();
      expect(bridge.currentStatus, equals(PlaybackStatus.playing));

      final diag = await bridge.getDiagnostics();
      expect(diag, isNotNull);
      expect(diag!.activeCodec, equals('hevc'));
      expect(diag.isHardwareAccelerated, isTrue);

      await bridge.pause();
      expect(bridge.currentStatus, equals(PlaybackStatus.paused));

      await bridge.dispose();
      expect(bridge.textureId, isNull);
    });
  });

  group('AvPlayerPlaybackBridge', () {
    test('Configures AirPlay and controls playback rate', () async {
      final bridge = AvPlayerPlaybackBridge(allowsAirPlay: true);
      await bridge.initialize();
      expect(bridge.allowsAirPlay, isTrue);

      await bridge.loadSource('http://127.0.0.1:8080/stream.m3u8');
      await bridge.play();
      expect(bridge.currentStatus, equals(PlaybackStatus.playing));

      final airplay = await bridge.getAirPlayStatus();
      expect(airplay.isAirPlayActive, isFalse);

      await bridge.setPlaybackSpeed(1.25);
      await bridge.dispose();
    });
  });

  group('PipController', () {
    test('Enters PiP, dispatches PiP transport actions, and exits PiP', () async {
      final pip = PipController();
      final isSupported = await pip.isSupported();
      expect(isSupported, isTrue);

      bool playCalled = false;
      bool pauseCalled = false;
      int skipSec = 0;

      pip.onPipPlay = () => playCalled = true;
      pip.onPipPause = () => pauseCalled = true;
      pip.onPipSkip = (s) => skipSec = s;

      final entered = await pip.enterPip(aspectRatioNumerator: 16, aspectRatioDenominator: 9);
      expect(entered, isTrue);
      expect(pip.status, equals(PipStatus.active));

      pip.handlePipAction('play');
      expect(playCalled, isTrue);

      pip.handlePipAction('pause');
      expect(pauseCalled, isTrue);

      pip.handlePipAction('skip', 15);
      expect(skipSec, equals(15));

      await pip.exitPip();
      expect(pip.status.isActive, isFalse);

      pip.dispose();
    });
  });

  group('BifParser & BifScrubber', () {
    test('Parses binary BIF buffer and retrieves closest thumbnail preview', () {
      final dummyJpeg = Uint8List.fromList([0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]);
      final bifBytes = BifParser.createMockBif(
        frameCount: 5,
        intervalMs: 10000, // 0s, 10s, 20s, 30s, 40s
        dummyImageBytes: dummyJpeg,
      );

      final parser = BifParser.parse(bifBytes);
      expect(parser.imageCount, equals(5));

      final scrubber = BifScrubber(parser: parser);
      expect(scrubber.hasThumbnails, isTrue);

      // Seek at 14s (should match 10s frame)
      final preview = scrubber.getPreviewAt(14000);
      expect(preview, isNotNull);
      expect(preview!.timestampMs, equals(14000));
      expect(preview.formattedTime, equals('00:14'));
      expect(preview.imageBytes.length, equals(dummyJpeg.length));

      // Seek at 38s (should match 30s frame)
      final preview2 = scrubber.getPreviewAt(38000);
      expect(preview2, isNotNull);
      expect(preview2!.formattedTime, equals('00:38'));
    });
  });

  group('MpvPlaybackBridge', () {
    test('Configures hardware acceleration and reports hardware info', () async {
      final bridge = MpvPlaybackBridge();
      await bridge.initialize();

      await bridge.loadSource('http://127.0.0.1:8080/movie.mkv');
      await bridge.play();
      expect(bridge.currentStatus, equals(PlaybackStatus.playing));

      final hwInfo = await bridge.getHardwareInfo();
      expect(hwInfo.isHardwareAccelerated, isTrue);
      expect(hwInfo.videoOutput, equals('gpu-next'));

      await bridge.pause();
      await bridge.dispose();
    });
  });

  group('GesturePlaybackController', () {
    test('Handles horizontal scrub drag, vertical volume, and double-tap jump', () {
      final gestures = GesturePlaybackController(enableHaptics: false);

      // Horizontal scrub
      gestures.onHorizontalDragStart(60);
      gestures.onHorizontalDragUpdate(50.0, 3600); // +40 seconds
      expect(gestures.state.isScrubbing, isTrue);
      expect(gestures.state.scrubPositionSeconds, equals(100));

      final finalPos = gestures.onHorizontalDragEnd();
      expect(finalPos, equals(100));
      expect(gestures.state.isScrubbing, isFalse);

      // Vertical drag volume
      final initVolume = gestures.state.volume;
      gestures.onVerticalDragVolume(-20.0); // Upward drag increases volume
      expect(gestures.state.volume, greaterThan(initVolume));
      gestures.onVerticalDragEnd();

      // Double tap jump
      final jumpPos = gestures.onDoubleTapSeek(true, 100, 3600); // Right side: +10s
      expect(jumpPos, equals(110));
      expect(gestures.state.seekJumpSeconds, equals(10));

      gestures.dispose();
    });
  });

  group('AudioTrackManager', () {
    test('Manages audio tracks and formats channel layouts correctly', () {
      final manager = AudioTrackManager();

      final tracks = [
        const AudioStreamTrack(
          streamIndex: 1,
          codec: 'aac',
          channels: 2,
          language: 'eng',
          title: 'English (Stereo)',
          isDefault: true,
        ),
        const AudioStreamTrack(
          streamIndex: 2,
          codec: 'eac3',
          channels: 6,
          language: 'eng',
          title: 'English (Dolby Digital Plus 5.1)',
        ),
        const AudioStreamTrack(
          streamIndex: 3,
          codec: 'truehd',
          channels: 8,
          language: 'spa',
          isPassthroughSupported: true,
        ),
      ];

      manager.loadTracks(tracks);
      expect(manager.tracks, hasLength(3));
      expect(manager.selectedTrack?.streamIndex, equals(1));
      expect(manager.tracks[1].channelLayout, equals('5.1 Surround'));
      expect(manager.tracks[2].channelLayout, equals('7.1 Surround'));

      final switched = manager.selectTrack(2);
      expect(switched, isTrue);
      expect(manager.selectedTrack?.streamIndex, equals(2));

      manager.dispose();
    });
  });

  group('StyledSubtitleEngine', () {
    test('Parses ASS formatted subtitles and strips markup tags', () {
      const assData = '''[Script Info]
Title: Sample ASS
ScriptType: v4.00+

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:05.50,0:00:10.00,Default,,0,0,0,,{\\b1}{\\an8}Welcome to Universal Media Hub\\NEnjoy 4K HDR
Dialogue: 0,0:00:12.00,0:00:16.50,Default,,0,0,0,,{\\i1}Clean Dialogue Text
''';

      final engine = StyledSubtitleEngine.parseAss(assData);
      expect(engine.cues, hasLength(2));

      final cue1 = engine.cues[0];
      expect(cue1.startTimeMs, equals(5500));
      expect(cue1.endTimeMs, equals(10000));
      expect(cue1.isBold, isTrue);
      expect(cue1.cleanText, equals('Welcome to Universal Media Hub\nEnjoy 4K HDR'));

      final cue2 = engine.cues[1];
      expect(cue2.isItalic, isTrue);
      expect(cue2.cleanText, equals('Clean Dialogue Text'));

      // Active cues lookup
      final active = engine.getActiveCues(7000);
      expect(active, hasLength(1));
      expect(active.first.cleanText, contains('Welcome'));
    });
  });

  group('PlaybackRecoveryManager', () {
    test('Detects stall and steps down quality ladder preserving position', () async {
      final bridge = SimulatedPlaybackBridge();
      await bridge.initialize();
      await bridge.loadSource('http://127.0.0.1:8080/stream.m3u8', startPositionSeconds: 120);

      int degradedToTier = -1;
      int resumedAtSec = -1;

      final recovery = PlaybackRecoveryManager(
        bridge: bridge,
        stallThreshold: const Duration(milliseconds: 50),
        onDegradeQuality: (tier, resumeSec) async {
          degradedToTier = tier;
          resumedAtSec = resumeSec;
        },
      );

      final healed = await recovery.healStall(3); // 3 quality tiers available
      expect(healed, isTrue);
      expect(degradedToTier, equals(1)); // Stepped down from 0 to 1
      expect(resumedAtSec, equals(120));
      expect(recovery.metrics.totalStalls, equals(1));
      expect(recovery.metrics.totalDegradations, equals(1));

      recovery.dispose();
      await bridge.dispose();
    });
  });
}
