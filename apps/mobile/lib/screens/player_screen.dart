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

class _MobilePlayerScreenState extends ConsumerState<MobilePlayerScreen> {
  bool _showControls = true;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      ref.read(playerNotifierProvider.notifier).startPlayback(
            mediaId: widget.mediaId,
            startPositionSeconds: widget.startPositionSeconds,
            durationSeconds: widget.durationSeconds,
          );
    });
  }

  @override
  Widget build(BuildContext context) {
    final playerState = ref.watch(playerNotifierProvider);

    return Scaffold(
      backgroundColor: Colors.black,
      body: GestureDetector(
        onTap: () {
          setState(() {
            _showControls = !_showControls;
          });
        },
        child: Stack(
          children: [
            // Video Surface simulation
            Center(
              child: playerState.isLoading
                  ? const CircularProgressIndicator(color: AppTheme.accent)
                  : Column(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        const Icon(Icons.movie_filter, color: AppTheme.surfaceLight, size: 80),
                        const SizedBox(height: 12),
                        Text(
                          widget.title,
                          style: const TextStyle(
                            color: AppTheme.textSecondary,
                            fontSize: 16,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                        if (playerState.decision != null)
                          Padding(
                            padding: const EdgeInsets.only(top: 8.0),
                            child: Container(
                              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                              decoration: BoxDecoration(
                                color: AppTheme.surfaceLight,
                                borderRadius: BorderRadius.circular(6),
                              ),
                              child: Text(
                                playerState.decision!.strategy.toJson(),
                                style: const TextStyle(
                                  color: AppTheme.accent,
                                  fontSize: 11,
                                  fontWeight: FontWeight.bold,
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
            ),

            // Subtitle overlay
            if (playerState.selectedSubtitle != null)
              Positioned(
                bottom: _showControls ? 120 : 40,
                left: 20,
                right: 20,
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                  decoration: BoxDecoration(
                    color: Colors.black.withAlpha(200),
                    borderRadius: BorderRadius.circular(6),
                  ),
                  child: Text(
                    playerState.selectedSubtitle!.title ?? 'Subtitle active',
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
                  padding: const EdgeInsets.fromLTRB(16, 40, 16, 16),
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
                        icon: const Icon(Icons.arrow_back, color: Colors.white),
                        onPressed: () {
                          ref.read(playerNotifierProvider.notifier).stopPlayback();
                          Navigator.of(context).pop();
                        },
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          widget.title,
                          style: const TextStyle(
                            color: Colors.white,
                            fontSize: 16,
                            fontWeight: FontWeight.bold,
                          ),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      IconButton(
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
                      icon: const Icon(Icons.replay_10, color: Colors.white),
                      onPressed: () {
                        final current = playerState.currentPositionSeconds;
                        final target = (current - 10).clamp(0, playerState.durationSeconds);
                        ref.read(playerNotifierProvider.notifier).updatePosition(target);
                      },
                    ),
                    const SizedBox(width: 32),
                    IconButton(
                      iconSize: 64,
                      icon: Icon(
                        playerState.isPlaying ? Icons.pause_circle_filled : Icons.play_circle_filled,
                        color: AppTheme.accent,
                      ),
                      onPressed: () {
                        ref
                            .read(playerNotifierProvider.notifier)
                            .setPlaying(!playerState.isPlaying);
                      },
                    ),
                    const SizedBox(width: 32),
                    IconButton(
                      iconSize: 40,
                      icon: const Icon(Icons.forward_10, color: Colors.white),
                      onPressed: () {
                        final current = playerState.currentPositionSeconds;
                        final target = (current + 10).clamp(0, playerState.durationSeconds);
                        ref.read(playerNotifierProvider.notifier).updatePosition(target);
                      },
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
                  padding: const EdgeInsets.fromLTRB(16, 16, 16, 32),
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
                          ref.read(playerNotifierProvider.notifier).updatePosition(target);
                        },
                      ),
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Text(
                            _formatDuration(playerState.currentPositionSeconds),
                            style: const TextStyle(color: Colors.white, fontSize: 12),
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
      ),
    );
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
