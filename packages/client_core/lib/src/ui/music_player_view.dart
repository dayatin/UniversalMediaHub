import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../models/media.dart';
import '../providers/audio_player_provider.dart';
import '../providers/providers.dart';

String formatAudioDuration(int totalSeconds) {
  final clamped = totalSeconds < 0 ? 0 : totalSeconds;
  final mins = clamped ~/ 60;
  final secs = clamped % 60;
  return '$mins:${secs.toString().padLeft(2, '0')}';
}

/// Shared Music Tracks Sliver for mobile and desktop library screens.
class UmhMusicTracksSliver extends ConsumerWidget {
  final List<AudioTrack> tracks;
  final Color accentColor;
  final Color surfaceColor;
  final Color mutedTextColor;

  const UmhMusicTracksSliver({
    super.key,
    required this.tracks,
    this.accentColor = Colors.cyanAccent,
    this.surfaceColor = const Color(0xFF1F2937),
    this.mutedTextColor = Colors.white54,
  });

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final audioState = ref.watch(audioPlayerProvider);

    if (tracks.isEmpty) {
      return SliverFillRemaining(
        hasScrollBody: false,
        child: Center(
          child: Text(
            'No music tracks found in library',
            style: TextStyle(color: mutedTextColor),
          ),
        ),
      );
    }

    return SliverList(
      delegate: SliverChildBuilderDelegate(
        (context, idx) {
          final track = tracks[idx];
          final isCurrent = audioState.currentTrack?.id == track.id;
          return Container(
            margin: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
            decoration: BoxDecoration(
              color: isCurrent ? accentColor.withAlpha(28) : surfaceColor,
              borderRadius: BorderRadius.circular(10),
              border: Border.all(
                color: isCurrent ? accentColor.withAlpha(140) : Colors.transparent,
              ),
            ),
            child: ListTile(
              leading: CircleAvatar(
                backgroundColor: isCurrent ? accentColor : Colors.black26,
                child: Icon(
                  isCurrent && audioState.isPlaying ? Icons.graphic_eq : Icons.music_note,
                  color: isCurrent ? Colors.black : accentColor,
                  size: 18,
                ),
              ),
              title: Text(
                track.title,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  color: isCurrent ? accentColor : Colors.white,
                  fontWeight: FontWeight.w600,
                  fontSize: 14,
                ),
              ),
              subtitle: Text(
                '${track.artist} • ${track.album}',
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(color: mutedTextColor, fontSize: 12),
              ),
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(
                    formatAudioDuration(track.durationSeconds),
                    style: TextStyle(color: mutedTextColor, fontSize: 12),
                  ),
                  const SizedBox(width: 8),
                  IconButton(
                    icon: Icon(
                      isCurrent && audioState.isPlaying ? Icons.pause_circle_filled : Icons.play_circle_fill,
                      color: accentColor,
                    ),
                    tooltip: isCurrent && audioState.isPlaying ? 'Pause track' : 'Play track',
                    onPressed: () {
                      final notifier = ref.read(audioPlayerProvider.notifier);
                      if (isCurrent) {
                        notifier.togglePlayPause();
                      } else {
                        notifier.playTrack(track, queue: tracks);
                      }
                    },
                  ),
                ],
              ),
              onTap: () {
                ref.read(audioPlayerProvider.notifier).playTrack(track, queue: tracks);
              },
            ),
          );
        },
        childCount: tracks.length,
      ),
    );
  }
}

/// Persistent cross-tab Audio Mini-Player Bar wired to `audioPlayerProvider`.
class UmhAudioMiniPlayerBar extends ConsumerWidget {
  final Color accentColor;
  final Color backgroundColor;

  const UmhAudioMiniPlayerBar({
    super.key,
    this.accentColor = Colors.cyanAccent,
    this.backgroundColor = const Color(0xFF111827),
  });

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final audioState = ref.watch(audioPlayerProvider);
    final track = audioState.currentTrack;
    if (track == null) {
      return const SizedBox.shrink();
    }

    final notifier = ref.read(audioPlayerProvider.notifier);
    final duration = audioState.durationSeconds > 0
        ? audioState.durationSeconds
        : track.durationSeconds;

    return Container(
      decoration: BoxDecoration(
        color: backgroundColor,
        border: Border(top: BorderSide(color: accentColor.withAlpha(70))),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          LinearProgressIndicator(
            value: audioState.progressFraction,
            minHeight: 2,
            backgroundColor: Colors.white12,
            color: accentColor,
          ),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
            child: Row(
              children: [
                Icon(Icons.album, color: accentColor, size: 22),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        track.title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: const TextStyle(
                          color: Colors.white,
                          fontSize: 13,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      Text(
                        '${track.artist} • ${formatAudioDuration(audioState.positionSeconds)} / ${formatAudioDuration(duration)}',
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: const TextStyle(color: Colors.white60, fontSize: 11),
                      ),
                    ],
                  ),
                ),
                IconButton(
                  icon: Icon(
                    Icons.shuffle,
                    size: 18,
                    color: audioState.isShuffled ? accentColor : Colors.white54,
                  ),
                  tooltip: 'Shuffle',
                  onPressed: notifier.toggleShuffle,
                ),
                IconButton(
                  icon: const Icon(Icons.skip_previous, color: Colors.white),
                  tooltip: 'Previous track',
                  onPressed: audioState.hasPrevious ? () => notifier.previous() : null,
                ),
                IconButton(
                  icon: Icon(
                    audioState.isPlaying ? Icons.pause_circle_filled : Icons.play_circle_filled,
                    color: accentColor,
                    size: 30,
                  ),
                  tooltip: audioState.isPlaying ? 'Pause' : 'Play',
                  onPressed: notifier.togglePlayPause,
                ),
                IconButton(
                  icon: const Icon(Icons.skip_next, color: Colors.white),
                  tooltip: 'Next track',
                  onPressed: audioState.hasNext ? () => notifier.next() : null,
                ),
                IconButton(
                  icon: Icon(
                    audioState.repeatMode == AudioRepeatMode.one ? Icons.repeat_one : Icons.repeat,
                    size: 18,
                    color: audioState.repeatMode == AudioRepeatMode.off ? Colors.white54 : accentColor,
                  ),
                  tooltip: 'Cycle repeat',
                  onPressed: notifier.cycleRepeatMode,
                ),
                IconButton(
                  icon: const Icon(Icons.close, size: 18, color: Colors.white54),
                  tooltip: 'Close audio player',
                  onPressed: notifier.stop,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
