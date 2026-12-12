import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/app_theme.dart';
import 'player_screen.dart';

class MediaScreen extends ConsumerWidget {
  const MediaScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final mediaState = ref.watch(mediaNotifierProvider);

    return Scaffold(
      appBar: AppBar(
        title: const Text('Universal Media Hub'),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: () => ref.read(mediaNotifierProvider.notifier).loadAll(),
          ),
        ],
      ),
      body: mediaState.isLoading
          ? const Center(child: CircularProgressIndicator(color: AppTheme.accent))
          : RefreshIndicator(
              color: AppTheme.accent,
              onRefresh: () => ref.read(mediaNotifierProvider.notifier).loadAll(),
              child: CustomScrollView(
                slivers: [
                  // Continue Watching Section
                  if (mediaState.continueWatching.isNotEmpty) ...[
                    const SliverToBoxAdapter(
                      child: Padding(
                        padding: EdgeInsets.fromLTRB(16, 16, 16, 8),
                        child: Text(
                          'Continue Watching',
                          style: TextStyle(
                            fontSize: 18,
                            fontWeight: FontWeight.bold,
                            color: AppTheme.textPrimary,
                          ),
                        ),
                      ),
                    ),
                    SliverToBoxAdapter(
                      child: SizedBox(
                        height: 180,
                        child: ListView.builder(
                          scrollDirection: Axis.horizontal,
                          padding: const EdgeInsets.symmetric(horizontal: 12),
                          itemCount: mediaState.continueWatching.length,
                          itemBuilder: (context, index) {
                            final item = mediaState.continueWatching[index];
                            return _ContinueWatchingCard(item: item);
                          },
                        ),
                      ),
                    ),
                  ],

                  // Domain Selector & Title
                  SliverToBoxAdapter(
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(16, 20, 16, 12),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          const Text(
                            'Library',
                            style: TextStyle(
                              fontSize: 18,
                              fontWeight: FontWeight.bold,
                              color: AppTheme.textPrimary,
                            ),
                          ),
                          const SizedBox(height: 10),
                          Wrap(
                            spacing: 6,
                            runSpacing: 6,
                            children: [
                              _DomainChip(
                                label: 'Movies',
                                isSelected: mediaState.selectedDomain == MediaDomain.movies,
                                onTap: () => ref
                                    .read(mediaNotifierProvider.notifier)
                                    .selectDomain(MediaDomain.movies),
                              ),
                              _DomainChip(
                                label: 'Series',
                                isSelected: mediaState.selectedDomain == MediaDomain.series,
                                onTap: () => ref
                                    .read(mediaNotifierProvider.notifier)
                                    .selectDomain(MediaDomain.series),
                              ),
                              _DomainChip(
                                label: 'Music',
                                isSelected: mediaState.selectedDomain == MediaDomain.music,
                                onTap: () => ref
                                    .read(mediaNotifierProvider.notifier)
                                    .selectDomain(MediaDomain.music),
                              ),
                              _DomainChip(
                                label: 'Photos',
                                isSelected: mediaState.selectedDomain == MediaDomain.photos,
                                onTap: () => ref
                                    .read(mediaNotifierProvider.notifier)
                                    .selectDomain(MediaDomain.photos),
                              ),
                            ],
                          ),
                        ],
                      ),
                    ),
                  ),

                  // Media Grid / Music / Photos
                  if (mediaState.selectedDomain == MediaDomain.movies)
                    _MovieGrid(movies: mediaState.movies)
                  else if (mediaState.selectedDomain == MediaDomain.series)
                    _SeriesGrid(seriesList: mediaState.series)
                  else if (mediaState.selectedDomain == MediaDomain.music)
                    UmhMusicTracksSliver(
                      tracks: mediaState.tracks,
                      accentColor: AppTheme.accent,
                      surfaceColor: AppTheme.surface,
                      mutedTextColor: AppTheme.textMuted,
                    )
                  else
                    UmhPhotoTimelineSliver(
                      photos: mediaState.photos,
                      timeline: mediaState.photoTimeline,
                      accentColor: AppTheme.accent,
                      surfaceColor: AppTheme.surface,
                      mutedTextColor: AppTheme.textMuted,
                    ),
                ],
              ),
            ),
    );
  }
}

class _DomainChip extends StatelessWidget {
  final String label;
  final bool isSelected;
  final VoidCallback onTap;

  const _DomainChip({
    required this.label,
    required this.isSelected,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return Material(
      color: isSelected ? AppTheme.accent : AppTheme.surfaceLight,
      borderRadius: BorderRadius.circular(16),
      child: InkWell(
        onTap: onTap,
        focusColor: AppTheme.accent.withAlpha(65),
        borderRadius: BorderRadius.circular(16),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
          child: Text(
            label,
            style: TextStyle(
              color: isSelected ? Colors.black : AppTheme.textPrimary,
              fontWeight: FontWeight.w600,
              fontSize: 13,
            ),
          ),
        ),
      ),
    );
  }
}

class _ContinueWatchingCard extends StatelessWidget {
  final ContinueWatchingItem item;

  const _ContinueWatchingCard({required this.item});

  @override
  Widget build(BuildContext context) {
    return Container(
      width: 220,
      margin: const EdgeInsets.symmetric(horizontal: 6),
      decoration: BoxDecoration(
        color: AppTheme.surface,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: AppTheme.surfaceLight),
      ),
      child: InkWell(
        onTap: () {
          Navigator.of(context).push(
            MaterialPageRoute(
              builder: (_) => MobilePlayerScreen(
                mediaId: item.mediaId,
                title: item.title,
                startPositionSeconds: item.positionSeconds,
                durationSeconds: item.durationSeconds,
              ),
            ),
          );
        },
        borderRadius: BorderRadius.circular(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Container(
                decoration: BoxDecoration(
                  color: AppTheme.surfaceLight,
                  borderRadius: const BorderRadius.vertical(top: Radius.circular(11)),
                ),
                child: const Center(
                  child: Icon(Icons.play_circle_fill, color: AppTheme.accent, size: 44),
                ),
              ),
            ),
            LinearProgressIndicator(
              value: item.progress.clamp(0.0, 1.0),
              backgroundColor: AppTheme.surfaceLight,
              color: AppTheme.accent,
              minHeight: 3,
            ),
            Padding(
              padding: const EdgeInsets.all(8.0),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    item.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      fontWeight: FontWeight.w600,
                      color: AppTheme.textPrimary,
                      fontSize: 13,
                    ),
                  ),
                  if (item.subtitle != null)
                    Text(
                      item.subtitle!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(color: AppTheme.textMuted, fontSize: 11),
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _MovieGrid extends StatelessWidget {
  final List<Movie> movies;

  const _MovieGrid({required this.movies});

  @override
  Widget build(BuildContext context) {
    if (movies.isEmpty) {
      return const SliverFillRemaining(
        hasScrollBody: false,
        child: Center(
          child: Text('No movies found in library', style: TextStyle(color: AppTheme.textMuted)),
        ),
      );
    }

    final maxExtent = UmhResponsive.gridMaxExtent(MediaQuery.sizeOf(context).width);
    return SliverPadding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
      sliver: SliverGrid(
        gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
          maxCrossAxisExtent: maxExtent,
          childAspectRatio: 0.65,
          crossAxisSpacing: 12,
          mainAxisSpacing: 12,
        ),
        delegate: SliverChildBuilderDelegate(
          (context, index) {
            final movie = movies[index];
            return _MovieCard(movie: movie);
          },
          childCount: movies.length,
        ),
      ),
    );
  }
}

class _MovieCard extends ConsumerWidget {
  final Movie movie;

  const _MovieCard({required this.movie});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final offlineDownloads = ref.watch(offlineModeProvider).downloads;
    final isOfflineReady = offlineDownloads.any(
      (d) => d.mediaId == movie.id && d.status == DownloadStatus.completed,
    );
    return Card(
      clipBehavior: Clip.antiAlias,
      child: InkWell(
        onTap: () {
          Navigator.of(context).push(
            MaterialPageRoute(
              builder: (_) => MobilePlayerScreen(
                mediaId: movie.id,
                title: movie.title,
                durationSeconds: movie.durationSeconds,
              ),
            ),
          );
        },
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Container(
                color: AppTheme.surfaceLight,
                child: Stack(
                  children: [
                    const Center(
                      child: Icon(Icons.movie, color: AppTheme.textMuted, size: 48),
                    ),
                    if (movie.isHdr)
                      Positioned(
                        top: 6,
                        left: 6,
                        child: Container(
                          padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                          decoration: BoxDecoration(
                            color: Colors.black.withAlpha(200),
                            borderRadius: BorderRadius.circular(4),
                            border: Border.all(color: AppTheme.accent, width: 0.8),
                          ),
                          child: const Text(
                            '4K HDR',
                            style: TextStyle(
                              color: AppTheme.accent,
                              fontSize: 9,
                              fontWeight: FontWeight.bold,
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.all(8.0),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    movie.title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      fontWeight: FontWeight.bold,
                      fontSize: 13,
                      color: AppTheme.textPrimary,
                    ),
                  ),
                  const SizedBox(height: 2),
                  Row(
                    children: [
                      Expanded(
                        child: Text(
                          '${movie.releaseYear ?? ''} • ${movie.resolution}',
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: const TextStyle(fontSize: 11, color: AppTheme.textMuted),
                        ),
                      ),
                      InkWell(
                        onTap: () {
                          if (isOfflineReady) {
                            ref.read(offlineModeProvider.notifier).deleteDownload(movie.id);
                          } else {
                            ref.read(offlineModeProvider.notifier).enqueueDownload(
                                  mediaId: movie.id,
                                  title: movie.title,
                                  totalBytes: 0,
                                );
                          }
                        },
                        child: Icon(
                          isOfflineReady
                              ? Icons.offline_pin
                              : Icons.download_for_offline_outlined,
                          size: 16,
                          color: isOfflineReady ? AppTheme.accent : AppTheme.textMuted,
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SeriesGrid extends StatelessWidget {
  final List<Series> seriesList;

  const _SeriesGrid({required this.seriesList});

  @override
  Widget build(BuildContext context) {
    if (seriesList.isEmpty) {
      return const SliverFillRemaining(
        hasScrollBody: false,
        child: Center(
          child: Text('No series found in library', style: TextStyle(color: AppTheme.textMuted)),
        ),
      );
    }

    final maxExtent = UmhResponsive.gridMaxExtent(MediaQuery.sizeOf(context).width);
    return SliverPadding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
      sliver: SliverGrid(
        gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
          maxCrossAxisExtent: maxExtent,
          childAspectRatio: 0.65,
          crossAxisSpacing: 12,
          mainAxisSpacing: 12,
        ),
        delegate: SliverChildBuilderDelegate(
          (context, index) {
            final series = seriesList[index];
            return Card(
              clipBehavior: Clip.antiAlias,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(
                    child: Container(
                      color: AppTheme.surfaceLight,
                      child: const Center(
                        child: Icon(Icons.tv, color: AppTheme.textMuted, size: 48),
                      ),
                    ),
                  ),
                  Padding(
                    padding: const EdgeInsets.all(8.0),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          series.title,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: const TextStyle(
                            fontWeight: FontWeight.bold,
                            fontSize: 13,
                            color: AppTheme.textPrimary,
                          ),
                        ),
                        const SizedBox(height: 2),
                        Text(
                          '${series.seasonsCount} Season${series.seasonsCount > 1 ? 's' : ''}',
                          style: const TextStyle(fontSize: 11, color: AppTheme.textMuted),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            );
          },
          childCount: seriesList.length,
        ),
      ),
    );
  }
}
