import 'package:flutter/material.dart';
import 'package:media_kit_video/media_kit_video.dart' as mkv;

/// Shared hardware-accelerated video surface wrapping `media_kit_video`'s [mkv.Video].
///
/// Renders native GPU texture output when a live [mkv.VideoController] is attached, and
/// displays a dark cinema fallback viewport when initializing or running in headless tests.
class UmhVideoSurface extends StatelessWidget {
  final Object? videoController;
  final String title;
  final String? badgeLabel;
  final bool isBuffering;
  final BoxFit fit;
  final Color accentColor;
  final IconData fallbackIcon;
  final SubtitleViewConfiguration subtitleViewConfiguration;

  const UmhVideoSurface({
    super.key,
    required this.videoController,
    required this.title,
    this.badgeLabel,
    this.isBuffering = false,
    this.fit = BoxFit.contain,
    this.accentColor = const Color(0xFF00E5FF),
    this.fallbackIcon = Icons.movie_filter,
    this.subtitleViewConfiguration = const mkv.SubtitleViewConfiguration(),
  });

  @override
  Widget build(BuildContext context) {
    final ctrl = videoController;
    if (ctrl is mkv.VideoController) {
      return mkv.Video(
        controller: ctrl,
        fit: fit,
        fill: Colors.black,
        controls: mkv.NoVideoControls,
        wakelock: true,
        subtitleViewConfiguration: subtitleViewConfiguration,
      );
    }

    return Container(
      color: Colors.black,
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              fallbackIcon,
              size: 80,
              color: Colors.white24,
            ),
            const SizedBox(height: 16),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 24),
              child: Text(
                title,
                textAlign: TextAlign.center,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(color: Colors.white54, fontSize: 16),
              ),
            ),
            if (badgeLabel != null && badgeLabel!.isNotEmpty) ...[
              const SizedBox(height: 8),
              Text(
                badgeLabel!,
                style: TextStyle(color: accentColor, fontSize: 12),
              ),
            ],
            if (isBuffering) ...[
              const SizedBox(height: 16),
              SizedBox(
                width: 24,
                height: 24,
                child: CircularProgressIndicator(
                  strokeWidth: 2,
                  color: accentColor,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

typedef SubtitleViewConfiguration = mkv.SubtitleViewConfiguration;
