import 'package:flutter/material.dart';
import 'package:client_core/client_core.dart';
import '../theme/tv_theme.dart';
import 'dpad_focus_builder.dart';

class TvHeroSpotlight extends StatelessWidget {
  final Movie? movie;
  final VoidCallback? onPlay;
  final VoidCallback? onDetails;

  const TvHeroSpotlight({
    super.key,
    this.movie,
    this.onPlay,
    this.onDetails,
  });

  @override
  Widget build(BuildContext context) {
    final screenWidth = MediaQuery.sizeOf(context).width;
    final hMargin = UmhResponsive.tvHorizontalOverscan(screenWidth);
    final tvScale = UmhResponsive.tvScaleForWidth(screenWidth);

    if (movie == null) {
      return Container(
        height: (260 * tvScale).clamp(200.0, 290.0),
        margin: EdgeInsets.fromLTRB(hMargin, 16, hMargin, 16),
        decoration: BoxDecoration(
          color: TvTheme.surface,
          borderRadius: BorderRadius.circular(16),
        ),
        child: const Center(
          child: Text('Discover great movies and series', style: TextStyle(color: TvTheme.textMuted)),
        ),
      );
    }

    final m = movie!;

    return Container(
      constraints: BoxConstraints(minHeight: (280 * tvScale).clamp(230.0, 340.0)),
      margin: EdgeInsets.fromLTRB(hMargin, 16, hMargin, 16),
      decoration: BoxDecoration(
        color: TvTheme.surface,
        borderRadius: BorderRadius.circular(16),
        gradient: const LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            Color(0xFF1E293B),
            Color(0xFF0F172A),
          ],
        ),
      ),
      child: Padding(
        padding: const EdgeInsets.all(32.0),
        child: Row(
          children: [
            Expanded(
              flex: 3,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  Row(
                    children: [
                      if (m.isHdr) ...[
                        Container(
                          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                          decoration: BoxDecoration(
                            color: Colors.black.withAlpha(160),
                            borderRadius: BorderRadius.circular(6),
                            border: Border.all(color: TvTheme.accent, width: 1.2),
                          ),
                          child: const Text(
                            '4K HDR',
                            style: TextStyle(
                              color: TvTheme.accent,
                              fontSize: 12,
                              fontWeight: FontWeight.bold,
                            ),
                          ),
                        ),
                        const SizedBox(width: 12),
                      ],
                      if (m.releaseYear != null) ...[
                        Text(
                          '${m.releaseYear}',
                          style: const TextStyle(
                            color: TvTheme.textSecondary,
                            fontSize: 16,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        const SizedBox(width: 12),
                      ],
                      if (m.genres.isNotEmpty)
                        Text(
                          m.genres.join(' • '),
                          style: const TextStyle(color: TvTheme.textMuted, fontSize: 14),
                        ),
                    ],
                  ),
                  const SizedBox(height: 12),
                  Text(
                    m.title,
                    style: const TextStyle(
                      fontSize: 32,
                      fontWeight: FontWeight.bold,
                      color: TvTheme.textPrimary,
                      letterSpacing: 0.5,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                  const SizedBox(height: 10),
                  Text(
                    m.overview ?? 'An unforgettable cinematic masterpiece available on your private hub.',
                    style: const TextStyle(color: TvTheme.textSecondary, fontSize: 15, height: 1.4),
                    maxLines: 3,
                    overflow: TextOverflow.ellipsis,
                  ),
                  const SizedBox(height: 20),
                  FocusTraversalGroup(
                    policy: ReadingOrderTraversalPolicy(),
                    child: Wrap(
                      spacing: 16,
                      runSpacing: 12,
                      children: [
                        DPadFocusBuilder(
                          autoFocus: true,
                          onSelect: onPlay,
                          borderRadius: BorderRadius.circular(10),
                          builder: (context, isFocused) {
                            return Container(
                              padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 12),
                              decoration: BoxDecoration(
                                color: isFocused ? TvTheme.accent : TvTheme.accent.withAlpha(220),
                                borderRadius: BorderRadius.circular(10),
                              ),
                              child: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  Icon(
                                    Icons.play_arrow,
                                    color: isFocused ? Colors.black : Colors.white,
                                    size: 24,
                                  ),
                                  const SizedBox(width: 8),
                                  Text(
                                    m.watchProgress > 0.03 ? 'Resume' : 'Play Now',
                                    style: TextStyle(
                                      color: isFocused ? Colors.black : Colors.white,
                                      fontWeight: FontWeight.bold,
                                      fontSize: 16,
                                    ),
                                  ),
                                ],
                              ),
                            );
                          },
                        ),
                        if (onDetails != null)
                          DPadFocusBuilder(
                            onSelect: onDetails,
                            borderRadius: BorderRadius.circular(10),
                            builder: (context, isFocused) {
                              return Container(
                                padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
                                decoration: BoxDecoration(
                                  color: isFocused
                                      ? TvTheme.surfaceLight
                                      : TvTheme.surfaceLight.withAlpha(180),
                                  borderRadius: BorderRadius.circular(10),
                                ),
                                child: Row(
                                  mainAxisSize: MainAxisSize.min,
                                  children: [
                                    Icon(
                                      Icons.info_outline,
                                      color: isFocused ? TvTheme.accent : Colors.white,
                                      size: 20,
                                    ),
                                    const SizedBox(width: 8),
                                    Text(
                                      'More Info',
                                      style: TextStyle(
                                        color: isFocused ? TvTheme.accent : Colors.white,
                                        fontWeight: FontWeight.w600,
                                        fontSize: 15,
                                      ),
                                    ),
                                  ],
                                ),
                              );
                            },
                          ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(width: 24),
            Expanded(
              flex: 2,
              child: Container(
                height: (210 * tvScale).clamp(170.0, 260.0),
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(14),
                  gradient: LinearGradient(
                    begin: Alignment.topRight,
                    end: Alignment.bottomLeft,
                    colors: [
                      TvTheme.accent.withAlpha(45),
                      TvTheme.surfaceLight.withAlpha(180),
                    ],
                  ),
                  border: Border.all(color: TvTheme.surfaceLight),
                ),
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    const Icon(
                      Icons.movie_creation,
                      size: 88,
                      color: TvTheme.accent,
                    ),
                    const SizedBox(height: 10),
                    Text(
                      m.resolution,
                      style: const TextStyle(
                        color: TvTheme.textPrimary,
                        fontWeight: FontWeight.bold,
                        fontSize: 14,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
