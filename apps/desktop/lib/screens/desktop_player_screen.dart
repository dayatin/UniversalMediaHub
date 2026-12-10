import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';

class DesktopPlayerScreen extends ConsumerStatefulWidget {
  final String mediaId;
  final String title;
  final int startPositionSeconds;
  final int durationSeconds;

  const DesktopPlayerScreen({
    super.key,
    required this.mediaId,
    required this.title,
    this.startPositionSeconds = 0,
    this.durationSeconds = 0,
  });

  @override
  ConsumerState<DesktopPlayerScreen> createState() => _DesktopPlayerScreenState();
}

class _DesktopPlayerScreenState extends ConsumerState<DesktopPlayerScreen> {
  final FocusNode _focusNode = FocusNode();
  bool _showControls = true;

  String get _clientPlatform {
    if (defaultTargetPlatform == TargetPlatform.macOS) {
      return 'MacNative';
    }
    return 'DesktopMpv';
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _focusNode.requestFocus();
      ref.read(playerNotifierProvider.notifier).startPlayback(
            mediaId: widget.mediaId,
            startPositionSeconds: widget.startPositionSeconds,
            durationSeconds: widget.durationSeconds,
            clientPlatform: _clientPlatform,
          );
    });
  }

  @override
  void dispose() {
    _focusNode.dispose();
    super.dispose();
  }

  void _handleKeyEvent(KeyEvent event) {
    if (event is! KeyDownEvent) return;
    final notifier = ref.read(playerNotifierProvider.notifier);
    final playerState = ref.read(playerNotifierProvider);
    final key = event.logicalKey;

    if (key == LogicalKeyboardKey.space || key == LogicalKeyboardKey.keyK) {
      notifier.togglePlayPause();
      setState(() => _showControls = true);
    } else if (key == LogicalKeyboardKey.arrowLeft || key == LogicalKeyboardKey.keyJ) {
      notifier.seekRelative(-10);
      setState(() => _showControls = true);
    } else if (key == LogicalKeyboardKey.arrowRight || key == LogicalKeyboardKey.keyL) {
      notifier.seekRelative(10);
      setState(() => _showControls = true);
    } else if (key == LogicalKeyboardKey.arrowUp) {
      notifier.setVolume((playerState.volume + 0.1).clamp(0.0, 1.0));
      setState(() => _showControls = true);
    } else if (key == LogicalKeyboardKey.arrowDown) {
      notifier.setVolume((playerState.volume - 0.1).clamp(0.0, 1.0));
      setState(() => _showControls = true);
    } else if (key == LogicalKeyboardKey.keyH) {
      notifier.toggleHardwareDecoding();
      setState(() => _showControls = true);
    } else if (key == LogicalKeyboardKey.escape) {
      notifier.stopPlayback();
      Navigator.of(context).pop();
    }
  }

  @override
  Widget build(BuildContext context) {
    final playerState = ref.watch(playerNotifierProvider);
    final telemetry = playerState.telemetry;
    final hwLabel = telemetry?.badgeLabel ??
        (playerState.hardwareDecodingEnabled ? 'HW (auto-safe)' : 'SW Decode');
    final strategyLabel = playerState.decision?.strategy.toJson() ?? 'DirectPlay';

    return Scaffold(
      backgroundColor: Colors.black,
      body: KeyboardListener(
        focusNode: _focusNode,
        autofocus: true,
        onKeyEvent: _handleKeyEvent,
        child: MouseRegion(
          onHover: (_) {
            if (!_showControls) {
              setState(() => _showControls = true);
            }
          },
          child: GestureDetector(
            onTap: () => setState(() => _showControls = !_showControls),
            child: Stack(
              children: [
                Positioned.fill(
                  child: UmhVideoSurface(
                    videoController: playerState.videoController,
                    title: widget.title,
                    isBuffering: playerState.isLoading || playerState.isBuffering,
                    accentColor: DesktopTheme.accent,
                    badgeLabel: '$strategyLabel • $hwLabel',
                  ),
                ),
                if (playerState.selectedSubtitle != null)
                  Positioned(
                    bottom: _showControls ? 132 : 40,
                    left: 80,
                    right: 80,
                    child: Center(
                      child: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
                        decoration: BoxDecoration(
                          color: Colors.black.withAlpha(200),
                          borderRadius: BorderRadius.circular(8),
                        ),
                        child: Text(
                          playerState.selectedSubtitle!.displayName,
                          style: const TextStyle(
                            color: Colors.white,
                            fontSize: 18,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ),
                    ),
                  ),
                if (_showControls) ...[
                  Positioned(
                    top: 0,
                    left: 0,
                    right: 0,
                    child: Container(
                      padding: const EdgeInsets.fromLTRB(20, 16, 20, 16),
                      decoration: BoxDecoration(
                        gradient: LinearGradient(
                          begin: Alignment.topCenter,
                          end: Alignment.bottomCenter,
                          colors: [Colors.black.withAlpha(220), Colors.transparent],
                        ),
                      ),
                      child: Row(
                        children: [
                          IconButton(
                            tooltip: 'Back to Library',
                            icon: const Icon(Icons.arrow_back, color: Colors.white),
                            onPressed: () {
                              ref.read(playerNotifierProvider.notifier).stopPlayback();
                              Navigator.of(context).pop();
                            },
                          ),
                          const SizedBox(width: 8),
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
                                    color: Colors.white,
                                    fontSize: 16,
                                    fontWeight: FontWeight.bold,
                                  ),
                                ),
                                const SizedBox(height: 2),
                                Text(
                                  'Space: Play/Pause • Left/Right: +/-10s • H: Toggle HW Decode',
                                  style: const TextStyle(
                                    color: DesktopTheme.textSecondary,
                                    fontSize: 11,
                                  ),
                                ),
                              ],
                            ),
                          ),
                          ActionChip(
                            backgroundColor: DesktopTheme.surfaceLight,
                            side: BorderSide(color: DesktopTheme.accent.withAlpha(120)),
                            label: Text(
                              '$strategyLabel • $hwLabel',
                              style: const TextStyle(
                                color: DesktopTheme.accent,
                                fontSize: 11,
                                fontWeight: FontWeight.bold,
                              ),
                            ),
                            onPressed: () {
                              ref.read(playerNotifierProvider.notifier).toggleHardwareDecoding();
                            },
                          ),
                          const SizedBox(width: 8),
                          IconButton(
                            tooltip: 'Audio Tracks',
                            icon: const Icon(Icons.audiotrack, color: Colors.white),
                            onPressed: () => _showAudioDialog(context, playerState),
                          ),
                          IconButton(
                            tooltip: 'Subtitles',
                            icon: Icon(
                              Icons.subtitles,
                              color: playerState.selectedSubtitle != null
                                  ? DesktopTheme.accent
                                  : Colors.white,
                            ),
                            onPressed: () => _showSubtitleDialog(context, playerState),
                          ),
                          IconButton(
                            tooltip: 'Quality & Speed',
                            icon: const Icon(Icons.high_quality, color: Colors.white),
                            onPressed: () => _showQualityDialog(context, playerState),
                          ),
                        ],
                      ),
                    ),
                  ),
                  Positioned(
                    bottom: 0,
                    left: 0,
                    right: 0,
                    child: Container(
                      padding: const EdgeInsets.fromLTRB(24, 16, 24, 20),
                      decoration: BoxDecoration(
                        gradient: LinearGradient(
                          begin: Alignment.bottomCenter,
                          end: Alignment.topCenter,
                          colors: [Colors.black.withAlpha(230), Colors.transparent],
                        ),
                      ),
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Slider(
                            value: playerState.durationSeconds > 0
                                ? (playerState.currentPositionSeconds /
                                        playerState.durationSeconds)
                                    .clamp(0.0, 1.0)
                                : 0.0,
                            activeColor: DesktopTheme.accent,
                            inactiveColor: DesktopTheme.surfaceLight,
                            onChanged: (val) {
                              final target = (val * playerState.durationSeconds).round();
                              ref.read(playerNotifierProvider.notifier).seekTo(target);
                            },
                          ),
                          Row(
                            children: [
                              IconButton(
                                tooltip: 'Seek Back 10s',
                                icon: const Icon(Icons.replay_10, color: Colors.white),
                                onPressed: () =>
                                    ref.read(playerNotifierProvider.notifier).seekRelative(-10),
                              ),
                              IconButton(
                                tooltip: playerState.isPlaying ? 'Pause' : 'Play',
                                iconSize: 36,
                                icon: Icon(
                                  playerState.isPlaying
                                      ? Icons.pause_circle_filled
                                      : Icons.play_circle_filled,
                                  color: DesktopTheme.accent,
                                ),
                                onPressed: () =>
                                    ref.read(playerNotifierProvider.notifier).togglePlayPause(),
                              ),
                              IconButton(
                                tooltip: 'Seek Forward 10s',
                                icon: const Icon(Icons.forward_10, color: Colors.white),
                                onPressed: () =>
                                    ref.read(playerNotifierProvider.notifier).seekRelative(10),
                              ),
                              const SizedBox(width: 12),
                              Text(
                                '${_formatDuration(playerState.currentPositionSeconds)} / '
                                '${_formatDuration(playerState.durationSeconds)}',
                                style: const TextStyle(
                                  color: Colors.white,
                                  fontSize: 13,
                                  fontWeight: FontWeight.w500,
                                ),
                              ),
                              const Spacer(),
                              PopupMenuButton<double>(
                                tooltip: 'Playback Speed',
                                color: DesktopTheme.surface,
                                onSelected: (speed) => ref
                                    .read(playerNotifierProvider.notifier)
                                    .setPlaybackSpeed(speed),
                                itemBuilder: (_) => const [
                                  PopupMenuItem(value: 0.75, child: Text('0.75x')),
                                  PopupMenuItem(value: 1.0, child: Text('1.0x (Normal)')),
                                  PopupMenuItem(value: 1.25, child: Text('1.25x')),
                                  PopupMenuItem(value: 1.5, child: Text('1.5x')),
                                  PopupMenuItem(value: 2.0, child: Text('2.0x')),
                                ],
                                child: Chip(
                                  backgroundColor: DesktopTheme.surfaceLight,
                                  label: Text(
                                    '${playerState.playbackSpeed}x',
                                    style: const TextStyle(color: Colors.white, fontSize: 12),
                                  ),
                                ),
                              ),
                              const SizedBox(width: 12),
                              const Icon(Icons.volume_up, color: Colors.white70, size: 18),
                              SizedBox(
                                width: 110,
                                child: Slider(
                                  value: playerState.volume.clamp(0.0, 1.0),
                                  activeColor: DesktopTheme.accent,
                                  inactiveColor: DesktopTheme.surfaceLight,
                                  onChanged: (v) =>
                                      ref.read(playerNotifierProvider.notifier).setVolume(v),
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
        ),
      ),
    );
  }

  void _showQualityDialog(BuildContext context, PlayerState state) {
    final tiers = state.decision?.qualityLadder ?? [];
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: DesktopTheme.surface,
        title: const Text('Stream Quality'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: tiers.isEmpty
              ? [
                  const ListTile(
                    title: Text('Original Source (Direct Play / Auto)'),
                    subtitle: Text('Zero transcode native passthrough'),
                  ),
                ]
              : tiers.map((tier) {
                  final selected = state.selectedQualityTierIndex == tier.tierIndex;
                  return ListTile(
                    title: Text(tier.label),
                    subtitle: Text(
                      '${tier.width}x${tier.height} • ${(tier.bitrateBps / 1000000).toStringAsFixed(1)} Mbps',
                    ),
                    trailing: selected
                        ? const Icon(Icons.check, color: DesktopTheme.accent)
                        : null,
                    onTap: () {
                      ref.read(playerNotifierProvider.notifier).selectQualityTier(tier.tierIndex);
                      Navigator.of(ctx).pop();
                    },
                  );
                }).toList(),
        ),
      ),
    );
  }

  void _showAudioDialog(BuildContext context, PlayerState state) {
    final tracks = state.audioTracks;
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: DesktopTheme.surface,
        title: const Text('Audio Tracks'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: tracks.isEmpty
              ? [const ListTile(title: Text('Default Audio Stream'))]
              : tracks.map((track) {
                  final selected =
                      state.selectedAudioTrack?.streamIndex == track.streamIndex;
                  return ListTile(
                    title: Text(track.displayName),
                    subtitle: Text('${track.language.toUpperCase()} • ${track.codec.toUpperCase()}'),
                    trailing: selected
                        ? const Icon(Icons.check, color: DesktopTheme.accent)
                        : null,
                    onTap: () {
                      ref.read(playerNotifierProvider.notifier).selectAudioTrack(track);
                      Navigator.of(ctx).pop();
                    },
                  );
                }).toList(),
        ),
      ),
    );
  }

  void _showSubtitleDialog(BuildContext context, PlayerState state) {
    final subs = state.subtitleTracks;
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: DesktopTheme.surface,
        title: const Text('Subtitles'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            ListTile(
              title: const Text('Off'),
              trailing: state.selectedSubtitle == null
                  ? const Icon(Icons.check, color: DesktopTheme.accent)
                  : null,
              onTap: () {
                ref.read(playerNotifierProvider.notifier).selectSubtitle(null);
                Navigator.of(ctx).pop();
              },
            ),
            ...subs.map((sub) {
              final selected = state.selectedSubtitle?.streamIndex == sub.streamIndex;
              return ListTile(
                title: Text(sub.displayName),
                subtitle: Text(sub.language.toUpperCase()),
                trailing: selected
                    ? const Icon(Icons.check, color: DesktopTheme.accent)
                    : null,
                onTap: () {
                  ref.read(playerNotifierProvider.notifier).selectSubtitle(sub);
                  Navigator.of(ctx).pop();
                },
              );
            }),
          ],
        ),
      ),
    );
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
