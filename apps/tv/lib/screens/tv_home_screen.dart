import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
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
  String _selectedCategory = 'All';

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _initializeClient();
    });
  }

  Future<void> _initializeClient() async {
    await ref.read(serverConnectionProvider.notifier).initialize();
    if (!mounted) return;
    ref.read(authNotifierProvider.notifier).initialize();
    ref.read(mediaNotifierProvider.notifier).loadAll();
    ref.read(offlineModeProvider.notifier).initialize();
  }

  void _navigateToPlayer(
    String mediaId,
    String title,
    int duration, {
    int startPositionSeconds = 0,
  }) {
    Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => TvPlayerScreen(
          mediaId: mediaId,
          title: title,
          startPositionSeconds: startPositionSeconds,
          durationSeconds: duration,
        ),
      ),
    );
  }

  void _showMovieInfoDialog(Movie movie) {
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: TvTheme.surface,
        title: Text(movie.title),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              '${movie.releaseYear ?? 'N/A'} • ${movie.resolution}${movie.isHdr ? ' • HDR' : ''}',
              style: const TextStyle(color: TvTheme.accent, fontWeight: FontWeight.w600),
            ),
            const SizedBox(height: 12),
            Text(
              movie.overview ?? 'No synopsis indexed yet.',
              style: const TextStyle(color: TvTheme.textSecondary),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Close'),
          ),
          ElevatedButton.icon(
            autofocus: true,
            style: ElevatedButton.styleFrom(
              backgroundColor: TvTheme.accent,
              foregroundColor: Colors.black,
            ),
            onPressed: () {
              Navigator.of(ctx).pop();
              _navigateToPlayer(movie.id, movie.title, movie.durationSeconds);
            },
            icon: const Icon(Icons.play_arrow),
            label: const Text('Play'),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final mediaState = ref.watch(mediaNotifierProvider);
    final connState = ref.watch(serverConnectionProvider);
    final authState = ref.watch(authNotifierProvider);
    final screenWidth = MediaQuery.sizeOf(context).width;
    final tvScale = UmhResponsive.tvScaleForWidth(screenWidth);
    final hPadding = UmhResponsive.tvHorizontalOverscan(screenWidth);

    final spotlightMovie = mediaState.movies.isNotEmpty ? mediaState.movies.first : null;

    final continueWatchingItems = mediaState.continueWatching
        .where((item) => !item.mediaId.startsWith('sess_'))
        .map((item) {
      return TvSwimlaneItem(
        id: item.mediaId,
        title: item.title,
        subtitle: item.subtitle,
        progress: item.progress,
        onSelect: () => _navigateToPlayer(
          item.mediaId,
          item.title,
          item.durationSeconds,
          startPositionSeconds: item.positionSeconds,
        ),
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
      final firstEp = s.seasons.isNotEmpty && s.seasons.first.episodes.isNotEmpty
          ? s.seasons.first.episodes.first
          : null;
      return TvSwimlaneItem(
        id: s.id,
        title: s.title,
        subtitle: '${s.seasonsCount} Season${s.seasonsCount > 1 ? 's' : ''}',
        onSelect: () => _navigateToPlayer(
          firstEp?.id ?? s.id,
          firstEp != null ? '${s.title} • ${firstEp.title}' : s.title,
          firstEp?.durationSeconds ?? 3600,
        ),
      );
    }).toList();

    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.mediaPlay): () {
          if (spotlightMovie != null) {
            _navigateToPlayer(
              spotlightMovie.id,
              spotlightMovie.title,
              spotlightMovie.durationSeconds,
            );
          }
        },
        const SingleActivator(LogicalKeyboardKey.mediaPlayPause): () {
          if (spotlightMovie != null) {
            _navigateToPlayer(
              spotlightMovie.id,
              spotlightMovie.title,
              spotlightMovie.durationSeconds,
            );
          }
        },
      },
      child: Scaffold(
        backgroundColor: TvTheme.background,
        body: mediaState.isLoading
            ? const Center(child: CircularProgressIndicator(color: TvTheme.accent))
            : FocusTraversalGroup(
                policy: ReadingOrderTraversalPolicy(),
                child: ListView(
                  padding: const EdgeInsets.only(bottom: 60),
                  children: [
                    const OfflineStatusBanner(accentColor: TvTheme.accent),
                    // Top D-Pad Quick Actions Bar (respects overscan margins)
                    FocusTraversalGroup(
                      policy: ReadingOrderTraversalPolicy(),
                      child: Padding(
                        padding: EdgeInsets.fromLTRB(hPadding, 20, hPadding, 8),
                        child: Row(
                          children: [
                            const Icon(Icons.live_tv_rounded, color: TvTheme.accent, size: 26),
                            const SizedBox(width: 10),
                            const Expanded(
                              child: Text(
                                'Universal Media Hub',
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  fontSize: 19,
                                  fontWeight: FontWeight.w800,
                                  letterSpacing: -0.2,
                                  color: TvTheme.textPrimary,
                                ),
                              ),
                            ),
                            DPadFocusBuilder(
                              onSelect: () {
                                showDialog<void>(
                                  context: context,
                                  builder: (ctx) => AlertDialog(
                                    backgroundColor: TvTheme.surface,
                                    content: const SizedBox(
                                      width: 520,
                                      child: UmhDeviceMeshPanel(
                                        accentColor: TvTheme.accent,
                                        surfaceColor: TvTheme.background,
                                        isTvMode: true,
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
                              },
                              borderRadius: BorderRadius.circular(10),
                              builder: (context, isFocused) => OutlinedButton.icon(
                                onPressed: () {
                                  showDialog<void>(
                                    context: context,
                                    builder: (ctx) => AlertDialog(
                                      backgroundColor: TvTheme.surface,
                                      content: const SizedBox(
                                        width: 520,
                                        child: UmhDeviceMeshPanel(
                                          accentColor: TvTheme.accent,
                                          surfaceColor: TvTheme.background,
                                          isTvMode: true,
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
                                },
                                style: OutlinedButton.styleFrom(
                                  foregroundColor:
                                      isFocused ? TvTheme.accent : TvTheme.textPrimary,
                                  side: BorderSide(
                                    color: isFocused ? TvTheme.accent : TvTheme.surfaceLight,
                                  ),
                                ),
                                icon: const Icon(Icons.hub_outlined, size: 16),
                                label: const Text('Mesh'),
                              ),
                            ),
                            const SizedBox(width: 8),
                            DPadFocusBuilder(
                              onSelect: () {
                                showServerConnectDialog(
                                  context,
                                  accentColor: TvTheme.accent,
                                );
                              },
                              borderRadius: BorderRadius.circular(10),
                              builder: (context, isFocused) => OutlinedButton.icon(
                                onPressed: () {
                                  showServerConnectDialog(
                                    context,
                                    accentColor: TvTheme.accent,
                                  );
                                },
                                style: OutlinedButton.styleFrom(
                                  foregroundColor:
                                      isFocused ? TvTheme.accent : TvTheme.textPrimary,
                                  side: BorderSide(
                                    color: isFocused ? TvTheme.accent : TvTheme.surfaceLight,
                                  ),
                                ),
                                icon: Icon(
                                  authState.isAuthenticated
                                      ? Icons.dns_outlined
                                      : Icons.login,
                                  size: 16,
                                ),
                                label: Text(
                                  authState.isAuthenticated
                                      ? connState.displayHost
                                      : 'Server & Sign In',
                                ),
                              ),
                            ),
                            const SizedBox(width: 8),
                            DPadFocusBuilder(
                              onSelect: () {
                                ref.read(mediaNotifierProvider.notifier).loadAll();
                              },
                              borderRadius: BorderRadius.circular(10),
                              builder: (context, isFocused) => OutlinedButton.icon(
                                onPressed: () {
                                  ref.read(mediaNotifierProvider.notifier).loadAll();
                                },
                                style: OutlinedButton.styleFrom(
                                  foregroundColor:
                                      isFocused ? TvTheme.accent : TvTheme.textPrimary,
                                  side: BorderSide(
                                    color: isFocused ? TvTheme.accent : TvTheme.surfaceLight,
                                  ),
                                ),
                                icon: const Icon(Icons.refresh_rounded, size: 16),
                                label: const Text('Refresh Library'),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),

                    // Leanback Category Filter Rail
                    FocusTraversalGroup(
                      policy: ReadingOrderTraversalPolicy(),
                      child: Padding(
                        padding: EdgeInsets.fromLTRB(hPadding, 4, hPadding, 8),
                        child: Wrap(
                          spacing: 12,
                          children: ['All', 'Movies', 'TV Shows'].map((cat) {
                            final active = _selectedCategory == cat;
                            return DPadFocusBuilder(
                              onSelect: () => setState(() => _selectedCategory = cat),
                              borderRadius: BorderRadius.circular(20),
                              builder: (context, isFocused) => GestureDetector(
                                onTap: () => setState(() => _selectedCategory = cat),
                                child: Container(
                                  padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 7),
                                  decoration: BoxDecoration(
                                    color: active
                                        ? TvTheme.accent
                                        : (isFocused ? TvTheme.surfaceLight : TvTheme.surface),
                                    borderRadius: BorderRadius.circular(20),
                                  ),
                                  child: Text(
                                    cat,
                                    style: TextStyle(
                                      color: active ? Colors.black : TvTheme.textPrimary,
                                      fontWeight: FontWeight.bold,
                                      fontSize: 13,
                                    ),
                                  ),
                                ),
                              ),
                            );
                          }).toList(),
                        ),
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
                      onDetails: spotlightMovie != null
                          ? () => _showMovieInfoDialog(spotlightMovie)
                          : null,
                    ),

                    // Continue Watching Swimlane
                    if (_selectedCategory == 'All' && continueWatchingItems.isNotEmpty)
                      TvSwimlane(
                        title: 'Continue Watching',
                        items: continueWatchingItems,
                        cardWidth: (260 * tvScale).roundToDouble(),
                        cardHeight: (200 * tvScale).roundToDouble(),
                      ),

                    // Movies Swimlane
                    if (_selectedCategory == 'All' || _selectedCategory == 'Movies')
                      TvSwimlane(
                        title: 'Featured Movies',
                        items: moviesItems,
                        cardWidth: (190 * tvScale).roundToDouble(),
                        cardHeight: (270 * tvScale).roundToDouble(),
                      ),

                    // Series Swimlane
                    if (_selectedCategory == 'All' || _selectedCategory == 'TV Shows')
                      TvSwimlane(
                        title: 'Popular TV Series',
                        items: seriesItems,
                        cardWidth: (190 * tvScale).roundToDouble(),
                        cardHeight: (270 * tvScale).roundToDouble(),
                      ),
                  ],
                ),
              ),
      ),
    );
  }
}
