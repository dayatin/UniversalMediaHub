import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/tv_theme.dart';
import '../widgets/dpad_focus_builder.dart';
import '../widgets/tv_hero_spotlight.dart';
import '../widgets/tv_swimlane.dart';
import 'tv_player_screen.dart';

class TvHomeScreen extends ConsumerStatefulWidget {
  const TvHomeScreen({super.key});

  @override
  ConsumerState<TvHomeScreen> createState() => _TvHomeScreenState();
}

class _TvHomeScreenState extends ConsumerState<TvHomeScreen> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      ref.read(authNotifierProvider.notifier).initialize();
      ref.read(mediaNotifierProvider.notifier).loadAll();
    });
  }

  void _navigateToPlayer(String mediaId, String title, int duration) {
    Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => TvPlayerScreen(
          mediaId: mediaId,
          title: title,
          durationSeconds: duration,
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final mediaState = ref.watch(mediaNotifierProvider);
    final screenWidth = MediaQuery.sizeOf(context).width;
    final tvScale = UmhResponsive.tvScaleForWidth(screenWidth);
    final hPadding = UmhResponsive.tvHorizontalOverscan(screenWidth);

    final spotlightMovie = mediaState.movies.isNotEmpty ? mediaState.movies.first : null;

    final continueWatchingItems = mediaState.continueWatching.map((item) {
      return TvSwimlaneItem(
        id: item.mediaId,
        title: item.title,
        subtitle: item.subtitle,
        progress: item.progress,
        onSelect: () => _navigateToPlayer(item.mediaId, item.title, item.durationSeconds),
      );
    }).toList();

    final moviesItems = mediaState.movies.map((movie) {
      return TvSwimlaneItem(
        id: movie.id,
        title: movie.title,
        subtitle: '${movie.releaseYear ?? ''} • ${movie.resolution}',
        badge: movie.isHdr ? '4K HDR' : null,
        onSelect: () => _navigateToPlayer(movie.id, movie.title, movie.durationSeconds),
      );
    }).toList();

    final seriesItems = mediaState.series.map((s) {
      return TvSwimlaneItem(
        id: s.id,
        title: s.title,
        subtitle: '${s.seasonsCount} Season${s.seasonsCount > 1 ? 's' : ''}',
        onSelect: () => _navigateToPlayer(s.id, s.title, 3600),
      );
    }).toList();

    return Scaffold(
      backgroundColor: TvTheme.background,
      body: mediaState.isLoading
          ? const Center(child: CircularProgressIndicator(color: TvTheme.accent))
          : FocusTraversalGroup(
              policy: ReadingOrderTraversalPolicy(),
              child: ListView(
                padding: const EdgeInsets.only(bottom: 60),
                children: [
                  // Top D-Pad Quick Actions Bar (respects overscan margins)
                  Padding(
                    padding: EdgeInsets.fromLTRB(hPadding, 20, hPadding, 12),
                    child: Row(
                      children: [
                        const Icon(Icons.live_tv, color: TvTheme.accent, size: 24),
                        const SizedBox(width: 10),
                        const Expanded(
                          child: Text(
                            'Universal Media Hub TV',
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              fontSize: 18,
                              fontWeight: FontWeight.bold,
                              color: TvTheme.textPrimary,
                            ),
                          ),
                        ),
                        DPadFocusBuilder(
                          onSelect: () {
                            ref.read(mediaNotifierProvider.notifier).loadAll();
                          },
                          borderRadius: BorderRadius.circular(8),
                          builder: (context, isFocused) => OutlinedButton.icon(
                            onPressed: () {
                              ref.read(mediaNotifierProvider.notifier).loadAll();
                            },
                            style: OutlinedButton.styleFrom(
                              foregroundColor: isFocused ? TvTheme.accent : TvTheme.textPrimary,
                              side: BorderSide(
                                color: isFocused ? TvTheme.accent : TvTheme.surfaceLight,
                              ),
                            ),
                            icon: const Icon(Icons.refresh, size: 16),
                            label: const Text('Refresh Library'),
                          ),
                        ),
                      ],
                    ),
                  ),

                  // TV Hero Spotlight
                  TvHeroSpotlight(
                    movie: spotlightMovie,
                    onPlay: spotlightMovie != null
                        ? () => _navigateToPlayer(
                              spotlightMovie.id,
                              spotlightMovie.title,
                              spotlightMovie.durationSeconds,
                            )
                        : null,
                  ),

                  // Continue Watching Swimlane
                  if (continueWatchingItems.isNotEmpty)
                    TvSwimlane(
                      title: 'Continue Watching',
                      items: continueWatchingItems,
                      cardWidth: (260 * tvScale).roundToDouble(),
                      cardHeight: (200 * tvScale).roundToDouble(),
                    ),

                  // Movies Swimlane
                  TvSwimlane(
                    title: 'Featured Movies',
                    items: moviesItems,
                    cardWidth: (190 * tvScale).roundToDouble(),
                    cardHeight: (270 * tvScale).roundToDouble(),
                  ),

                  // Series Swimlane
                  TvSwimlane(
                    title: 'Popular TV Series',
                    items: seriesItems,
                    cardWidth: (190 * tvScale).roundToDouble(),
                    cardHeight: (270 * tvScale).roundToDouble(),
                  ),
                ],
              ),
            ),
    );
  }
}
