import 'dart:async';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/app_theme.dart';

class MobilePlayerScreen extends ConsumerStatefulWidget {
  final String mediaId;
  final String title;
  final int startPositionSeconds;
  final int durationSeconds;

  const MobilePlayerScreen({
    super.key,
    required this.mediaId,
    required this.title,
    this.startPositionSeconds = 0,
    this.durationSeconds = 0,
  });

  @override
  ConsumerState<MobilePlayerScreen> createState() => _MobilePlayerScreenState();
}

class _MobilePlayerScreenState extends ConsumerState<MobilePlayerScreen>
    with WidgetsBindingObserver {
  bool _showControls = true;
  late final GesturePlaybackController _gestureController;
  late final PipController _pipController;
  StreamSubscription<GesturePlaybackState>? _gestureSub;
  StreamSubscription<PipStatus>? _pipSub;
  GesturePlaybackState _gestureState = const GesturePlaybackState();
  PipStatus _pipStatus = PipStatus.available;
  double? _lastTapDx;
  bool _draggingLeftHalf = false;

  String get _clientPlatform {
    if (defaultTargetPlatform == TargetPlatform.iOS) {
      return 'IosNative';
    }
    return 'AndroidMobile';
  }

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _gestureController = GesturePlaybackController();
    _pipController = PipController(channel: MethodChannelPipPlatformChannel());
    _pipController.onPipPlay = () => ref.read(playerNotifierProvider.notifier).setPlaying(true);
    _pipController.onPipPause = () => ref.read(playerNotifierProvider.notifier).setPlaying(false);
    _pipController.onPipSkip = (sec) => ref.read(playerNotifierProvider.notifier).seekRelative(sec);

    _gestureSub = _gestureController.stateStream.listen((gs) {
      if (mounted) {
        setState(() => _gestureState = gs);
      }
    });
    _pipSub = _pipController.statusStream.listen((ps) {
      if (mounted) {
        setState(() => _pipStatus = ps);
      }
    });

    WidgetsBinding.instance.addPostFrameCallback((_) {
      ref.read(playerNotifierProvider.notifier).startPlayback(
            mediaId: widget.mediaId,
            startPositionSeconds: widget.startPositionSeconds,
            durationSeconds: widget.durationSeconds,
            clientPlatform: _clientPlatform,
          );
    });
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    final isPlaying = ref.read(playerNotifierProvider).isPlaying;
    if (state == AppLifecycleState.paused) {
      _pipController.onAppPaused(isVideoPlaying: isPlaying);
    } else if (state == AppLifecycleState.resumed && _pipStatus.isActive) {
      _pipController.exitPip();
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _gestureSub?.cancel();
    _pipSub?.cancel();
    _gestureController.dispose();
    _pipController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final playerState = ref.watch(playerNotifierProvider);
    final telemetry = playerState.telemetry;
    final hwLabel = telemetry?.badgeLabel ??
        (playerState.hardwareDecodingEnabled ? 'HW (auto-safe)' : 'SW');
    final strategyLabel = playerState.decision?.strategy.toJson() ?? 'DirectPlay';

    return Scaffold(
      backgroundColor: Colors.black,
      body: LayoutBuilder(
        builder: (context, constraints) {
          final width = constraints.maxWidth > 0 ? constraints.maxWidth : 400.0;
          return GestureDetector(
            onTap: () {
              setState(() {
                _showControls = !_showControls;
              });
            },
            onDoubleTapDown: (details) {
              _lastTapDx = details.localPosition.dx;
            },
            onDoubleTap: () {
              final isRightSide = (_lastTapDx ?? width / 2) >= width / 2;
              final target = _gestureController.onDoubleTapSeek(
                isRightSide,
                playerState.currentPositionSeconds,
                playerState.durationSeconds,
              );
              ref.read(playerNotifierProvider.notifier).seekTo(target);
            },
            onHorizontalDragStart: (_) {
              _gestureController.onHorizontalDragStart(playerState.currentPositionSeconds);
            },
            onHorizontalDragUpdate: (details) {
              _gestureController.onHorizontalDragUpdate(
                details.delta.dx,
                playerState.durationSeconds,
              );
            },
            onHorizontalDragEnd: (_) {
              final target = _gestureController.onHorizontalDragEnd();
              ref.read(playerNotifierProvider.notifier).seekTo(target);
            },
            onVerticalDragStart: (details) {
              _draggingLeftHalf = details.localPosition.dx < width / 2;
            },
            onVerticalDragUpdate: (details) {
              if (_draggingLeftHalf) {
                _gestureController.onVerticalDragBrightness(details.delta.dy);
              } else {
                _gestureController.onVerticalDragVolume(details.delta.dy);
                ref.read(playerNotifierProvider.notifier).setVolume(_gestureController.state.volume);
              }
            },
            onVerticalDragEnd: (_) {
              _gestureController.onVerticalDragEnd();
            },
            child: Stack(
              children: [
                // Native hardware-accelerated video surface (Media3 / AVPlayer via media_kit)
                Positioned.fill(
                  child: UmhVideoSurface(
                    videoController: playerState.videoController,
                    title: widget.title,
                    isBuffering: playerState.isLoading || playerState.isBuffering,
                    accentColor: AppTheme.accent,
                    badgeLabel: playerState.decision != null ? '$strategyLabel • $hwLabel' : null,
                  ),
                ),

                // Gesture Brightness Attenuation Overlay
                if (_gestureState.brightness < 0.99)
                  Positioned.fill(
                    child: IgnorePointer(
                      child: Container(
                        color: Colors.black.withAlpha(
                          ((1.0 - _gestureState.brightness) * 180).round().clamp(0, 180),
                        ),
                      ),
                    ),
                  ),

                // Active Gesture HUD Indicator (Scrub / Volume / Brightness / Seek Jump)
                if (_gestureState.activeGesture != GestureActionType.none)
                  Center(
                    child: IgnorePointer(
                      child: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 10),
                        decoration: BoxDecoration(
                          color: Colors.black.withAlpha(210),
                          borderRadius: BorderRadius.circular(10),
                          border: Border.all(color: AppTheme.accent.withAlpha(140)),
                        ),
                        child: Text(
                          _formatGestureHud(_gestureState),
                          style: const TextStyle(
                            color: Colors.white,
                            fontSize: 15,
                            fontWeight: FontWeight.bold,
                          ),
                        ),
                      ),
                    ),
                  ),

                // Subtitle overlay
                if (playerState.selectedSubtitle != null)
                  Positioned(
                    bottom: _showControls ? 132 : 40,
                    left: 20,
                    right: 20,
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                      decoration: BoxDecoration(
                        color: Colors.black.withAlpha(200),
                        borderRadius: BorderRadius.circular(6),
                      ),
                      child: Text(
                        playerState.selectedSubtitle!.displayName,
                        textAlign: TextAlign.center,
                        style: const TextStyle(
                          color: Colors.white,
                          fontSize: 16,
                          fontWeight: FontWeight.bold,
                        ),
                      ),
                    ),
                  ),

                // Controls overlay
                if (_showControls) ...[
                  // Top Bar
                  Positioned(
                    top: 0,
                    left: 0,
                    right: 0,
                    child: Container(
                      padding: const EdgeInsets.fromLTRB(12, 40, 12, 16),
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
                            tooltip: 'Back',
                            icon: const Icon(Icons.arrow_back, color: Colors.white),
                            onPressed: () {
                              ref.read(playerNotifierProvider.notifier).stopPlayback();
                              Navigator.of(context).pop();
                            },
                          ),
                          const SizedBox(width: 4),
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Text(
                                  widget.title,
                                  style: const TextStyle(
                                    color: Colors.white,
                                    fontSize: 16,
                                    fontWeight: FontWeight.bold,
                                  ),
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                ),
                                Text(
                                  '$strategyLabel • $hwLabel',
                                  style: const TextStyle(
                                    color: AppTheme.accent,
                                    fontSize: 11,
                                    fontWeight: FontWeight.w600,
                                  ),
                                  maxLines: 1,
                                  overflow: TextOverflow.ellipsis,
                                ),
                              ],
                            ),
                          ),
                          IconButton(
                            tooltip: 'Picture-in-Picture',
                            icon: Icon(
                              Icons.picture_in_picture_alt,
                              color: _pipStatus.isActive ? AppTheme.accent : Colors.white,
                            ),
                            onPressed: () => _pipController.enterPip(),
                          ),
                          IconButton(
                            tooltip: 'Audio Tracks',
                            icon: const Icon(Icons.audiotrack, color: Colors.white),
                            onPressed: () => _showAudioSheet(context, playerState),
                          ),
                          IconButton(
                            tooltip: 'Subtitles',
                            icon: Icon(
                              Icons.subtitles,
                              color: playerState.selectedSubtitle != null
                                  ? AppTheme.accent
                                  : Colors.white,
                            ),
                            onPressed: () => _showSubtitleSheet(context, playerState),
                          ),
                          IconButton(
                            tooltip: 'Quality',
                            icon: const Icon(Icons.high_quality, color: Colors.white),
                            onPressed: () => _showQualitySheet(context, playerState),
                          ),
                        ],
                      ),
                    ),
                  ),

              // Center Controls
              Center(
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    IconButton(
                      iconSize: 40,
                      tooltip: 'Rewind 10s',
                      icon: const Icon(Icons.replay_10, color: Colors.white),
                      onPressed: () =>
                          ref.read(playerNotifierProvider.notifier).seekRelative(-10),
                    ),
                    const SizedBox(width: 32),
                    IconButton(
                      iconSize: 64,
                      tooltip: playerState.isPlaying ? 'Pause' : 'Play',
                      icon: Icon(
                        playerState.isPlaying ? Icons.pause_circle_filled : Icons.play_circle_filled,
                        color: AppTheme.accent,
                      ),
                      onPressed: () {
                        ref.read(playerNotifierProvider.notifier).togglePlayPause();
                      },
                    ),
                    const SizedBox(width: 32),
                    IconButton(
                      iconSize: 40,
                      tooltip: 'Forward 10s',
                      icon: const Icon(Icons.forward_10, color: Colors.white),
                      onPressed: () =>
                          ref.read(playerNotifierProvider.notifier).seekRelative(10),
                    ),
                  ],
                ),
              ),

              // Bottom Bar
              Positioned(
                bottom: 0,
                left: 0,
                right: 0,
                child: Container(
                  padding: const EdgeInsets.fromLTRB(16, 16, 16, 28),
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
                      Slider(
                        value: playerState.durationSeconds > 0
                            ? (playerState.currentPositionSeconds / playerState.durationSeconds)
                                .clamp(0.0, 1.0)
                            : 0.0,
                        activeColor: AppTheme.accent,
                        inactiveColor: AppTheme.surfaceLight,
                        onChanged: (val) {
                          final target = (val * playerState.durationSeconds).round();
                          ref.read(playerNotifierProvider.notifier).seekTo(target);
                        },
                      ),
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Text(
                            _formatDuration(playerState.currentPositionSeconds),
                            style: const TextStyle(color: Colors.white, fontSize: 12),
                          ),
                          Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              ActionChip(
                                visualDensity: VisualDensity.compact,
                                backgroundColor: AppTheme.surfaceLight,
                                label: Text(
                                  playerState.hardwareDecodingEnabled ? 'HW On' : 'SW Decode',
                                  style: const TextStyle(color: AppTheme.accent, fontSize: 11),
                                ),
                                onPressed: () => ref
                                    .read(playerNotifierProvider.notifier)
                                    .toggleHardwareDecoding(),
                              ),
                              const SizedBox(width: 8),
                              PopupMenuButton<double>(
                                color: AppTheme.surface,
                                onSelected: (speed) => ref
                                    .read(playerNotifierProvider.notifier)
                                    .setPlaybackSpeed(speed),
                                itemBuilder: (_) => const [
                                  PopupMenuItem(value: 0.75, child: Text('0.75x')),
                                  PopupMenuItem(value: 1.0, child: Text('1.0x')),
                                  PopupMenuItem(value: 1.25, child: Text('1.25x')),
                                  PopupMenuItem(value: 1.5, child: Text('1.5x')),
                                  PopupMenuItem(value: 2.0, child: Text('2.0x')),
                                ],
                                child: Chip(
                                  visualDensity: VisualDensity.compact,
                                  backgroundColor: AppTheme.surfaceLight,
                                  label: Text(
                                    '${playerState.playbackSpeed}x',
                                    style: const TextStyle(color: Colors.white, fontSize: 11),
                                  ),
                                ),
                              ),
                            ],
                          ),
                          Text(
                            _formatDuration(playerState.durationSeconds),
                            style: const TextStyle(color: Colors.white, fontSize: 12),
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
      );
        },
      ),
    );
  }

  String _formatGestureHud(GesturePlaybackState gs) {
    switch (gs.activeGesture) {
      case GestureActionType.scrub:
        return 'Seek ${_formatDuration(gs.scrubPositionSeconds)}';
      case GestureActionType.volume:
        return 'Volume ${(gs.volume * 100).round()}%';
      case GestureActionType.brightness:
        return 'Brightness ${(gs.brightness * 100).round()}%';
      case GestureActionType.seekJump:
        final delta = gs.seekJumpSeconds ?? 0;
        return delta >= 0 ? '+${delta}s' : '${delta}s';
      case GestureActionType.none:
        return '';
    }
  }

  void _showQualitySheet(BuildContext context, PlayerState state) {
    final tiers = state.decision?.qualityLadder ?? [];
    showModalBottomSheet(
      context: context,
      backgroundColor: AppTheme.surface,
      builder: (context) {
        return SafeArea(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Padding(
                padding: EdgeInsets.all(16.0),
                child: Text(
                  'Select Video Quality',
                  style: TextStyle(fontWeight: FontWeight.bold, fontSize: 16),
                ),
              ),
              if (tiers.isEmpty)
                const ListTile(
                  title: Text('Original (Direct Play)'),
                  subtitle: Text('Zero-transcode native container & codec stream'),
                ),
              ...tiers.map((tier) {
                final isSelected = state.selectedQualityTierIndex == tier.tierIndex;
                return ListTile(
                  title: Text(tier.label),
                  subtitle: Text('${tier.width}x${tier.height} • ${(tier.bitrateBps / 1000000).toStringAsFixed(1)} Mbps'),
                  trailing: isSelected ? const Icon(Icons.check, color: AppTheme.accent) : null,
                  onTap: () {
                    ref.read(playerNotifierProvider.notifier).selectQualityTier(tier.tierIndex);
                    Navigator.of(context).pop();
                  },
                );
              }),
            ],
          ),
        );
      },
    );
  }

  void _showAudioSheet(BuildContext context, PlayerState state) {
    final tracks = state.audioTracks;
    showModalBottomSheet(
      context: context,
      backgroundColor: AppTheme.surface,
      builder: (context) {
        return SafeArea(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Padding(
                padding: EdgeInsets.all(16.0),
                child: Text(
                  'Audio Tracks',
                  style: TextStyle(fontWeight: FontWeight.bold, fontSize: 16),
                ),
              ),
              if (tracks.isEmpty)
                const ListTile(title: Text('Default Audio Stream')),
              ...tracks.map((track) {
                final isSelected =
                    state.selectedAudioTrack?.streamIndex == track.streamIndex;
                return ListTile(
                  title: Text(track.displayName),
                  subtitle: Text('${track.language.toUpperCase()} • ${track.codec.toUpperCase()}'),
                  trailing: isSelected ? const Icon(Icons.check, color: AppTheme.accent) : null,
                  onTap: () {
                    ref.read(playerNotifierProvider.notifier).selectAudioTrack(track);
                    Navigator.of(context).pop();
                  },
                );
              }),
            ],
          ),
        );
      },
    );
  }

  void _showSubtitleSheet(BuildContext context, PlayerState state) {
    final subs = state.subtitleTracks;
    showModalBottomSheet(
      context: context,
      backgroundColor: AppTheme.surface,
      builder: (context) {
        return SafeArea(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Padding(
                padding: EdgeInsets.all(16.0),
                child: Text(
                  'Subtitles',
                  style: TextStyle(fontWeight: FontWeight.bold, fontSize: 16),
                ),
              ),
              ListTile(
                title: const Text('Off'),
                trailing: state.selectedSubtitle == null
                    ? const Icon(Icons.check, color: AppTheme.accent)
                    : null,
                onTap: () {
                  ref.read(playerNotifierProvider.notifier).selectSubtitle(null);
                  Navigator.of(context).pop();
                },
              ),
              ...subs.map((sub) {
                final isSelected = state.selectedSubtitle?.streamIndex == sub.streamIndex;
                return ListTile(
                  title: Text(sub.displayName),
                  subtitle: Text(sub.language.toUpperCase()),
                  trailing: isSelected ? const Icon(Icons.check, color: AppTheme.accent) : null,
                  onTap: () {
                    ref.read(playerNotifierProvider.notifier).selectSubtitle(sub);
                    Navigator.of(context).pop();
                  },
                );
              }),
            ],
          ),
        );
      },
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
