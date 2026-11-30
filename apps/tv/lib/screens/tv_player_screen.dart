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

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _playerFocusNode.requestFocus();
      ref.read(playerNotifierProvider.notifier).startPlayback(
            mediaId: widget.mediaId,
            startPositionSeconds: widget.startPositionSeconds,
            durationSeconds: widget.durationSeconds,
          );
    });
  }

  @override
  void dispose() {
    _playerFocusNode.dispose();
    super.dispose();
  }

  void _handleKeyEvent(KeyEvent event) {
    if (event is! KeyDownEvent) return;

    final playerNotifier = ref.read(playerNotifierProvider.notifier);
    final playerState = ref.read(playerNotifierProvider);

    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.select ||
        key == LogicalKeyboardKey.enter ||
        key == LogicalKeyboardKey.space) {
      playerNotifier.setPlaying(!playerState.isPlaying);
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.arrowLeft) {
      final current = playerState.currentPositionSeconds;
      final target = (current - 10).clamp(0, playerState.durationSeconds);
      playerNotifier.updatePosition(target);
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.arrowRight) {
      final current = playerState.currentPositionSeconds;
      final target = (current + 10).clamp(0, playerState.durationSeconds);
      playerNotifier.updatePosition(target);
      setState(() => _showOsd = true);
    } else if (key == LogicalKeyboardKey.escape ||
        key == LogicalKeyboardKey.backspace ||
        key == LogicalKeyboardKey.goBack) {
      playerNotifier.stopPlayback();
      Navigator.of(context).pop();
    }
  }

  @override
  Widget build(BuildContext context) {
    final playerState = ref.watch(playerNotifierProvider);

    return Scaffold(
      backgroundColor: Colors.black,
      body: KeyboardListener(
        focusNode: _playerFocusNode,
        autofocus: true,
        onKeyEvent: _handleKeyEvent,
        child: Stack(
          children: [
            // Video Display Simulation
            Center(
              child: playerState.isLoading
                  ? const CircularProgressIndicator(color: TvTheme.accent)
                  : Column(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        const Icon(Icons.tv, size: 100, color: TvTheme.surfaceLight),
                        const SizedBox(height: 16),
                        Text(
                          widget.title,
                          style: const TextStyle(
                            fontSize: 24,
                            fontWeight: FontWeight.bold,
                            color: TvTheme.textPrimary,
                          ),
                        ),
                        const SizedBox(height: 8),
                        if (playerState.decision != null)
                          Container(
                            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
                            decoration: BoxDecoration(
                              color: TvTheme.surfaceLight,
                              borderRadius: BorderRadius.circular(6),
                            ),
                            child: Text(
                              'Strategy: ${playerState.decision!.strategy.toJson()}',
                              style: const TextStyle(color: TvTheme.accent, fontSize: 13),
                            ),
                          ),
                      ],
                    ),
            ),

            // Subtitle Banner
            if (playerState.selectedSubtitle != null)
              Positioned(
                bottom: 80,
                left: 100,
                right: 100,
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 10),
                  decoration: BoxDecoration(
                    color: Colors.black.withAlpha(200),
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Text(
                    playerState.selectedSubtitle!.title ?? 'Subtitle Active',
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
                  padding: const EdgeInsets.fromLTRB(40, 40, 40, 20),
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [Colors.black.withAlpha(220), Colors.transparent],
                    ),
                  ),
                  child: Row(
                    children: [
                      const Icon(Icons.play_circle_filled, color: TvTheme.accent, size: 28),
                      const SizedBox(width: 12),
                      Text(
                        widget.title,
                        style: const TextStyle(
                          fontSize: 20,
                          fontWeight: FontWeight.bold,
                          color: Colors.white,
                        ),
                      ),
                      const Spacer(),
                      const Text(
                        'D-PAD: Left/Right to Seek • Center to Pause • Back to Exit',
                        style: TextStyle(color: TvTheme.textMuted, fontSize: 14),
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
