import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/tv_theme.dart';

class TvPlayerScreen extends ConsumerStatefulWidget {
  final String mediaId;
  final String title;
  final int startPositionSeconds;
  final int durationSeconds;

  const TvPlayerScreen({
    super.key,
    required this.mediaId,
    required this.title,
    this.startPositionSeconds = 0,
    this.durationSeconds = 0,
  });

  @override
  ConsumerState<TvPlayerScreen> createState() => _TvPlayerScreenState();
}

class _TvPlayerScreenState extends ConsumerState<TvPlayerScreen> {
  final FocusNode _playerFocusNode = FocusNode();
  bool _showOsd = true;
  Timer? _osdTimer;

  void _resetOsdTimer() {
    _osdTimer?.cancel();
    if (!_showOsd) {
      setState(() => _showOsd = true);
    }
    _osdTimer = Timer(const Duration(seconds: 6), () {
      if (!mounted) return;
      final playing = ref.read(playerNotifierProvider).isPlaying;
      if (playing && _showOsd) {
        setState(() => _showOsd = false);
      }
    });
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _playerFocusNode.requestFocus();
      _resetOsdTimer();
      ref.read(playerNotifierProvider.notifier).startPlayback(
            mediaId: widget.mediaId,
            startPositionSeconds: widget.startPositionSeconds,
            durationSeconds: widget.durationSeconds,
            clientPlatform: 'AndroidTvMedia3',
          );
    });
  }

  @override
  void dispose() {
    _osdTimer?.cancel();
    _playerFocusNode.dispose();
    super.dispose();
  }

  void _handleKeyEvent(KeyEvent event) {
    if (event is! KeyDownEvent) return;

    final playerNotifier = ref.read(playerNotifierProvider.notifier);

    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.select ||
        key == LogicalKeyboardKey.enter ||
        key == LogicalKeyboardKey.space ||
        key == LogicalKeyboardKey.mediaPlayPause) {
      playerNotifier.togglePlayPause();
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.mediaPlay) {
      playerNotifier.setPlaying(true);
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.mediaPause) {
      playerNotifier.setPlaying(false);
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.arrowLeft || key == LogicalKeyboardKey.mediaRewind) {
      playerNotifier.seekRelative(-10);
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.arrowRight || key == LogicalKeyboardKey.mediaFastForward) {
      playerNotifier.seekRelative(10);
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.channelUp) {
      _cycleAudioTrack(ref.read(playerNotifierProvider));
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.channelDown) {
      _cycleSubtitle(ref.read(playerNotifierProvider));
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.mediaStop ||
        key == LogicalKeyboardKey.escape ||
        key == LogicalKeyboardKey.backspace ||
        key == LogicalKeyboardKey.goBack) {
      playerNotifier.stopPlayback();
      Navigator.of(context).pop();
    } else {
      setState(() => _showOsd = !_showOsd);
    }
  }

  @override
  Widget build(BuildContext context) {
    final playerState = ref.watch(playerNotifierProvider);
    final telemetry = playerState.telemetry;
    final hwLabel = telemetry?.badgeLabel ??
        (playerState.hardwareDecodingEnabled ? 'HW MediaCodec' : 'SW');
    final strategyLabel = playerState.decision?.strategy.toJson() ?? 'DirectPlay';

    return Scaffold(
      backgroundColor: Colors.black,
      body: KeyboardListener(
        focusNode: _playerFocusNode,
        autofocus: true,
        onKeyEvent: _handleKeyEvent,
        child: Stack(
          children: [
            // Hardware-accelerated 10-foot video output (Media3 / libmpv via media_kit)
            Positioned.fill(
              child: UmhVideoSurface(
                videoController: playerState.videoController,
                title: widget.title,
                isBuffering: playerState.isLoading || playerState.isBuffering,
                accentColor: TvTheme.accent,
                fallbackIcon: Icons.tv,
                badgeLabel: playerState.decision != null
                    ? 'Strategy: $strategyLabel • $hwLabel'
                    : null,
              ),
            ),

            // Subtitle Banner
            if (playerState.selectedSubtitle != null)
              Positioned(
                bottom: 92,
                left: 100,
                right: 100,
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 10),
                  decoration: BoxDecoration(
                    color: Colors.black.withAlpha(200),
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Text(
                    playerState.selectedSubtitle!.displayName,
                    textAlign: TextAlign.center,
                    style: const TextStyle(
                      color: Colors.white,
                      fontSize: 22,
                      fontWeight: FontWeight.bold,
                    ),
                  ),
                ),
              ),

            // 10-Foot OSD Overlay
            if (_showOsd) ...[
              // Top title & transport bar
              Positioned(
                top: 0,
                left: 0,
                right: 0,
                child: Container(
                  padding: const EdgeInsets.fromLTRB(40, 36, 40, 20),
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [Colors.black.withAlpha(220), Colors.transparent],
                    ),
                  ),
                  child: Row(
                    children: [
                      Icon(
                        playerState.isPlaying ? Icons.pause_circle_filled : Icons.play_circle_filled,
                        color: TvTheme.accent,
                        size: 32,
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Text(
                              widget.title,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(
                                fontSize: 20,
                                fontWeight: FontWeight.bold,
                                color: Colors.white,
                              ),
                            ),
                            Text(
                              '$strategyLabel • $hwLabel',
                              style: const TextStyle(
                                color: TvTheme.accent,
                                fontSize: 13,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ],
                        ),
                      ),
                      const Text(
                        'D-PAD: Left/Right to Seek • Center/PlayPause to Toggle • Back to Exit',
                        style: TextStyle(color: TvTheme.textMuted, fontSize: 13),
                      ),
                      const SizedBox(width: 16),
                      FocusTraversalGroup(
                        policy: ReadingOrderTraversalPolicy(),
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            if (playerState.audioTracks.isNotEmpty)
                              IconButton(
                                tooltip: 'Select Audio Track (${playerState.audioTracks.length})',
                                icon: const Icon(Icons.audiotrack_rounded, color: Colors.white),
                                onPressed: () => _showAudioTrackDialog(playerState),
                              ),
                            if (playerState.subtitleTracks.isNotEmpty)
                              IconButton(
                                tooltip: 'Select Subtitle Track',
                                icon: Icon(
                                  Icons.subtitles_rounded,
                                  color: playerState.selectedSubtitle != null
                                      ? TvTheme.accent
                                      : Colors.white,
                                ),
                                onPressed: () => _showSubtitleTrackDialog(playerState),
                              ),
                            IconButton(
                              tooltip: 'Toggle Hardware Decode',
                              icon: Icon(
                                Icons.memory,
                                color: playerState.hardwareDecodingEnabled
                                    ? TvTheme.accent
                                    : Colors.white54,
                              ),
                              onPressed: () =>
                                  ref.read(playerNotifierProvider.notifier).toggleHardwareDecoding(),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),

              // Bottom Progress Bar
              Positioned(
                bottom: 0,
                left: 0,
                right: 0,
                child: Container(
                  padding: const EdgeInsets.fromLTRB(40, 20, 40, 40),
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.bottomCenter,
                      end: Alignment.topCenter,
                      colors: [Colors.black.withAlpha(220), Colors.transparent],
                    ),
                  ),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      ClipRRect(
                        borderRadius: BorderRadius.circular(4),
                        child: LinearProgressIndicator(
                          value: playerState.durationSeconds > 0
                              ? (playerState.currentPositionSeconds / playerState.durationSeconds)
                                  .clamp(0.0, 1.0)
                              : 0.0,
                          minHeight: 8,
                          backgroundColor: TvTheme.surfaceLight,
                          color: TvTheme.accent,
                        ),
                      ),
                      const SizedBox(height: 12),
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Text(
                            _formatDuration(playerState.currentPositionSeconds),
                            style: const TextStyle(
                              color: Colors.white,
                              fontSize: 16,
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                          Text(
                            _formatDuration(playerState.durationSeconds),
                            style: const TextStyle(
                              color: Colors.white,
                              fontSize: 16,
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }

  void _showAudioTrackDialog(PlayerState state) {
    final tracks = state.audioTracks;
    if (tracks.isEmpty) return;
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: TvTheme.surface,
        title: Text('Audio Tracks (${tracks.length})'),
        content: SizedBox(
          width: 420,
          child: ListView.builder(
            shrinkWrap: true,
            itemCount: tracks.length,
            itemBuilder: (_, idx) {
              final track = tracks[idx];
              final selected =
                  state.selectedAudioTrack?.streamIndex == track.streamIndex;
              return ListTile(
                autofocus: selected || idx == 0,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(10),
                ),
                selected: selected,
                selectedTileColor: TvTheme.accent.withAlpha(45),
                leading: Icon(
                  selected ? Icons.check_circle : Icons.audiotrack_outlined,
                  color: selected ? TvTheme.accent : TvTheme.textSecondary,
                ),
                title: Text(
                  track.displayName,
                  style: TextStyle(
                    color: selected ? TvTheme.accent : TvTheme.textPrimary,
                    fontWeight: selected ? FontWeight.bold : FontWeight.normal,
                  ),
                ),
                onTap: () {
                  ref.read(playerNotifierProvider.notifier).selectAudioTrack(track);
                  Navigator.of(ctx).pop();
                  _resetOsdTimer();
                },
              );
            },
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Close'),
          ),
        ],
      ),
    );
  }

  void _showSubtitleTrackDialog(PlayerState state) {
    final subs = state.subtitleTracks;
    if (subs.isEmpty) return;
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: TvTheme.surface,
        title: const Text('Subtitles / CC'),
        content: SizedBox(
          width: 420,
          child: ListView(
            shrinkWrap: true,
            children: [
              ListTile(
                autofocus: state.selectedSubtitle == null,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(10),
                ),
                selected: state.selectedSubtitle == null,
                selectedTileColor: TvTheme.accent.withAlpha(45),
                leading: Icon(
                  state.selectedSubtitle == null
                      ? Icons.check_circle
                      : Icons.subtitles_off_outlined,
                  color: state.selectedSubtitle == null
                      ? TvTheme.accent
                      : TvTheme.textSecondary,
                ),
                title: const Text('Off'),
                onTap: () {
                  ref.read(playerNotifierProvider.notifier).selectSubtitle(null);
                  Navigator.of(ctx).pop();
                  _resetOsdTimer();
                },
              ),
              ...subs.map((sub) {
                final selected =
                    state.selectedSubtitle?.streamIndex == sub.streamIndex;
                return ListTile(
                  autofocus: selected,
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(10),
                  ),
                  selected: selected,
                  selectedTileColor: TvTheme.accent.withAlpha(45),
                  leading: Icon(
                    selected ? Icons.check_circle : Icons.subtitles_outlined,
                    color: selected ? TvTheme.accent : TvTheme.textSecondary,
                  ),
                  title: Text(
                    sub.displayName,
                    style: TextStyle(
                      color: selected ? TvTheme.accent : TvTheme.textPrimary,
                      fontWeight: selected ? FontWeight.bold : FontWeight.normal,
                    ),
                  ),
                  onTap: () {
                    ref.read(playerNotifierProvider.notifier).selectSubtitle(sub);
                    Navigator.of(ctx).pop();
                    _resetOsdTimer();
                  },
                );
              }),
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Close'),
          ),
        ],
      ),
    );
  }

  void _cycleAudioTrack(PlayerState state) {
    final tracks = state.audioTracks;
    if (tracks.isEmpty) return;
    final idx = tracks.indexWhere(
      (t) => t.streamIndex == state.selectedAudioTrack?.streamIndex,
    );
    final next = tracks[(idx + 1) % tracks.length];
    ref.read(playerNotifierProvider.notifier).selectAudioTrack(next);
  }

  void _cycleSubtitle(PlayerState state) {
    final subs = state.subtitleTracks;
    if (subs.isEmpty) return;
    if (state.selectedSubtitle == null) {
      ref.read(playerNotifierProvider.notifier).selectSubtitle(subs.first);
      return;
    }
    final idx = subs.indexWhere(
      (s) => s.streamIndex == state.selectedSubtitle?.streamIndex,
    );
    if (idx + 1 >= subs.length) {
      ref.read(playerNotifierProvider.notifier).selectSubtitle(null);
    } else {
      ref.read(playerNotifierProvider.notifier).selectSubtitle(subs[idx + 1]);
    }
  }

  String _formatDuration(int totalSeconds) {
    final hours = totalSeconds ~/ 3600;
    final minutes = (totalSeconds % 3600) ~/ 60;
    final seconds = totalSeconds % 60;

    if (hours > 0) {
      return '$hours:${minutes.toString().padLeft(2, '0')}:${seconds.toString().padLeft(2, '0')}';
    }
    return '$minutes:${seconds.toString().padLeft(2, '0')}';
  }
}
