import 'dart:convert';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:client_core/client_core.dart';

void main() {
  group('SimulatedPlaybackBridge', () {
    test('Initializes, loads source, plays, pauses, and seeks', () async {
      final bridge = SimulatedPlaybackBridge();
      await bridge.initialize();
      expect(bridge.currentStatus, equals(PlaybackStatus.idle));

      await bridge.loadSource('http://127.0.0.1:8080/stream.m3u8', startPositionSeconds: 10);
      expect(bridge.currentStatus, equals(PlaybackStatus.ready));
      expect(bridge.currentPosition.inSeconds, equals(10));
      expect(bridge.loadedUrl, equals('http://127.0.0.1:8080/stream.m3u8'));

      await bridge.play();
      expect(bridge.currentStatus, equals(PlaybackStatus.playing));

      await bridge.seek(const Duration(seconds: 45));
      expect(bridge.currentPosition.inSeconds, equals(45));

      await bridge.setPlaybackSpeed(1.5);
      expect(bridge.currentSpeed, equals(1.5));

      await bridge.setVolume(0.8);
      expect(bridge.currentVolume, equals(0.8));

      await bridge.pause();
      expect(bridge.currentStatus, equals(PlaybackStatus.paused));

      await bridge.dispose();
    });
  });

  group('WebVttSubtitle Parser', () {
    test('Parses WebVTT cues and matches cues at given timestamp', () {
      const vtt = '''WEBVTT

1
00:00:10.500 --> 00:00:15.000
Welcome to Universal Media Hub.

2
00:00:16.000 --> 00:00:20.500
Seamless cross-platform playback.
''';

      final subtitle = WebVttSubtitle.parse(vtt);
      expect(subtitle.cues, hasLength(2));

      expect(subtitle.cues[0].startTimeMs, equals(10500));
      expect(subtitle.cues[0].endTimeMs, equals(15000));
      expect(subtitle.cues[0].text, equals('Welcome to Universal Media Hub.'));

      // Before cue 1
      expect(subtitle.getActiveCues(5000), isEmpty);

      // During cue 1
      final active = subtitle.getActiveCues(12000);
      expect(active, hasLength(1));
      expect(active.first.text, equals('Welcome to Universal Media Hub.'));

      // Between cues
      expect(subtitle.getActiveCues(15500), isEmpty);

      // During cue 2
      final active2 = subtitle.getActiveCues(18000);
      expect(active2, hasLength(1));
      expect(active2.first.text, equals('Seamless cross-platform playback.'));
    });
  });

  group('PlaybackController', () {
    test('Starts playback, updates cues, and terminates cleanly', () async {
      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/streaming/decision') {
          return http.Response(
            jsonEncode({
              'strategy': 'TranscodeHls',
              'transcode_reason': 'Container conversion',
              'hls_master_playlist_url': '/api/v1/streaming/hls/sess-1/master.m3u8',
              'quality_ladder': [
                {
                  'tier_index': 0,
                  'label': '1080p',
                  'width': 1920,
                  'height': 1080,
                  'bitrate_bps': 5000000,
                  'fps': 30,
                }
              ],
            }),
            200,
          );
        } else if (request.url.path == '/api/v1/streaming/sessions') {
          return http.Response(
            jsonEncode({
              'session_id': 'sess-1',
              'media_id': 'med-100',
              'profile_id': 'prof-1',
              'strategy': 'TranscodeHls',
              'selected_tier_index': 0,
              'start_position_seconds': 0,
              'started_at': DateTime.now().toIso8601String(),
              'last_heartbeat_at': DateTime.now().toIso8601String(),
            }),
            200,
          );
        } else if (request.url.path.contains('/heartbeat')) {
          return http.Response('{"status":"ok"}', 200);
        } else if (request.method == 'DELETE' && request.url.path.contains('/sessions/sess-1')) {
          return http.Response('{"status":"terminated"}', 200);
        } else if (request.url.path.contains('/watch-history/progress')) {
          return http.Response('{"status":"saved"}', 200);
        }
        return http.Response('Not Found', 404);
      });

      final apiClient = ApiClient(baseUrl: 'http://127.0.0.1:8080', httpClient: mockClient);
      final bridge = SimulatedPlaybackBridge();
      final controller = PlaybackController(apiClient: apiClient, bridge: bridge);

      await controller.initialize();

      final started = await controller.startPlayback(mediaId: 'med-100');
      expect(started, isTrue);
      expect(controller.session, isNotNull);
      expect(controller.session!.sessionId, equals('sess-1'));
      expect(controller.decision!.strategy, equals(PlaybackStrategy.transcodeHls));
      expect(bridge.currentStatus, equals(PlaybackStatus.playing));

      // Test subtitles
      const vtt = '''WEBVTT

00:00:00.000 --> 00:00:10.000
Opening Title Card
''';
      controller.loadSubtitleContent(vtt);
      await bridge.seek(const Duration(seconds: 2));
      // Allow async position broadcast
      await Future.delayed(const Duration(milliseconds: 20));
      expect(controller.activeCues, hasLength(1));
      expect(controller.activeCues.first.text, equals('Opening Title Card'));

      await controller.pause();
      expect(bridge.currentStatus, equals(PlaybackStatus.paused));

      await controller.stop();
      expect(controller.session, isNull);

      await controller.dispose();
    });
  });
}
