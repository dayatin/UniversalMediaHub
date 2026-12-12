import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:client_core/client_core.dart';
import '../theme/desktop_theme.dart';
import 'desktop_player_screen.dart';

class DesktopMediaView extends ConsumerWidget {
  final FocusNode? searchFocusNode;

  const DesktopMediaView({super.key, this.searchFocusNode});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final mediaState = ref.watch(mediaNotifierProvider);

    return Scaffold(
      backgroundColor: DesktopTheme.background,
      body: Column(
        children: [
          // Top Filter Bar (wraps gracefully on split/compact windows)
          Container(
            width: double.infinity,
            padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
            color: DesktopTheme.surface,
            child: LayoutBuilder(
              builder: (context, constraints) {
                final isCompactBar = constraints.maxWidth < 680;
                return Wrap(
                  spacing: 16,
                  runSpacing: 10,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  alignment: WrapAlignment.spaceBetween,
                  children: [
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        const Text(
                          'Media Library',
                          style: TextStyle(
                            fontSize: 20,
                            fontWeight: FontWeight.bold,
                            color: DesktopTheme.textPrimary,
                          ),
                        ),
                        const SizedBox(width: 8),
                        _TabButton(
                          label: 'Movies',
                          isSelected: mediaState.selectedDomain == MediaDomain.movies,
                          onTap: () => ref
                              .read(mediaNotifierProvider.notifier)
                              .selectDomain(MediaDomain.movies),
                        ),
                        _TabButton(
                          label: 'Series',
                          isSelected: mediaState.selectedDomain == MediaDomain.series,
                          onTap: () => ref
                              .read(mediaNotifierProvider.notifier)
                              .selectDomain(MediaDomain.series),
                        ),
                        _TabButton(
                          label: 'Music',
                          isSelected: mediaState.selectedDomain == MediaDomain.music,
                          onTap: () => ref
                              .read(mediaNotifierProvider.notifier)
                              .selectDomain(MediaDomain.music),
                        ),
                        _TabButton(
                          label: 'Photos',
                          isSelected: mediaState.selectedDomain == MediaDomain.photos,
                          onTap: () => ref
                              .read(mediaNotifierProvider.notifier)
                              .selectDomain(MediaDomain.photos),
                        ),
                      ],
                    ),
                    Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        SizedBox(
                          width: isCompactBar
                              ? (constraints.maxWidth - 60).clamp(140.0, 260.0)
                              : 260,
                          height: 36,
                          child: TextField(
                            focusNode: searchFocusNode,
                            onChanged: (val) =>
                                ref.read(mediaNotifierProvider.notifier).setSearchQuery(val),
                            style: const TextStyle(fontSize: 13, color: DesktopTheme.textPrimary),
                            decoration: InputDecoration(
                              hintText: 'Search title, actor, genre...',
                              hintStyle: const TextStyle(color: DesktopTheme.textMuted, fontSize: 13),
                              prefixIcon: const Icon(Icons.search, size: 16, color: DesktopTheme.textMuted),
                              filled: true,
                              fillColor: DesktopTheme.surfaceLight,
                              contentPadding: const EdgeInsets.symmetric(vertical: 0),
                              border: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(8),
                                borderSide: BorderSide.none,
                              ),
                            ),
                          ),
                        ),
                        const SizedBox(width: 8),
                        IconButton(
                          icon: const Icon(Icons.refresh, size: 20, color: DesktopTheme.textSecondary),
                          onPressed: () => ref.read(mediaNotifierProvider.notifier).loadAll(),
                          tooltip: 'Refresh Library',
                        ),
                      ],
                    ),
                  ],
                );
              },
            ),
          ),

          // Content
          Expanded(
            child: mediaState.isLoading
                ? const Center(child: CircularProgressIndicator(color: DesktopTheme.accent))
                : Padding(
                    padding: const EdgeInsets.all(20),
                    child: CustomScrollView(
                      slivers: [
                        // Continue Watching Row
                        if (mediaState.continueWatching.isNotEmpty) ...[
                          const SliverToBoxAdapter(
                            child: Padding(
                              padding: EdgeInsets.only(bottom: 12),
                              child: Text(
                                'Continue Watching',
                                style: TextStyle(
                                  fontSize: 16,
                                  fontWeight: FontWeight.bold,
                                  color: DesktopTheme.textPrimary,
                                ),
                              ),
                            ),
                          ),
                          SliverToBoxAdapter(
                            child: SizedBox(
                              height: 160,
                              child: ListView.builder(
                                scrollDirection: Axis.horizontal,
                                itemCount: mediaState.continueWatching.length,
                                itemBuilder: (context, index) {
                                  final item = mediaState.continueWatching[index];
                                  return _DesktopContinueWatchingCard(item: item);
                                },
                              ),
                            ),
                          ),
                          const SliverToBoxAdapter(child: SizedBox(height: 24)),
                        ],

                        // Grid / Music / Photos
                        if (mediaState.selectedDomain == MediaDomain.movies)
                          _DesktopMovieGrid(movies: mediaState.movies)
                        else if (mediaState.selectedDomain == MediaDomain.series)
                          _DesktopSeriesGrid(seriesList: mediaState.series)
                        else if (mediaState.selectedDomain == MediaDomain.music)
                          UmhMusicTracksSliver(
                            tracks: mediaState.tracks,
                            accentColor: DesktopTheme.accent,
                            surfaceColor: DesktopTheme.surface,
                            mutedTextColor: DesktopTheme.textMuted,
                          )
                        else
                          UmhPhotoTimelineSliver(
                            photos: mediaState.photos,
                            timeline: mediaState.photoTimeline,
                            accentColor: DesktopTheme.accent,
                            surfaceColor: DesktopTheme.surface,
                            mutedTextColor: DesktopTheme.textMuted,
                          ),
                      ],
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}

class _TabButton extends StatelessWidget {
  final String label;
  final bool isSelected;
  final VoidCallback onTap;

  const _TabButton({
    required this.label,
    required this.isSelected,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return Material(
      color: isSelected ? DesktopTheme.accent : DesktopTheme.surfaceLight,
      borderRadius: BorderRadius.circular(6),
      child: InkWell(
        onTap: onTap,
        focusColor: DesktopTheme.accent.withAlpha(60),
        borderRadius: BorderRadius.circular(6),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
          child: Text(
            label,
            style: TextStyle(
              color: isSelected ? Colors.black : DesktopTheme.textPrimary,
              fontWeight: FontWeight.bold,
              fontSize: 12,
            ),
          ),
        ),
      ),
    );
  }
}

class _DesktopContinueWatchingCard extends StatelessWidget {
  final ContinueWatchingItem item;

  const _DesktopContinueWatchingCard({required this.item});

  @override
  Widget build(BuildContext context) {
    return Container(
      width: 240,
      margin: const EdgeInsets.only(right: 12),
      decoration: BoxDecoration(
        color: DesktopTheme.surface,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: DesktopTheme.surfaceLight),
      ),
      child: InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: () {
          Navigator.of(context).push(
            MaterialPageRoute(
              builder: (_) => DesktopPlayerScreen(
                mediaId: item.mediaId,
                title: item.title,
                startPositionSeconds: item.positionSeconds,
                durationSeconds: item.durationSeconds,
              ),
            ),
          );
        },
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: Container(
                color: DesktopTheme.surfaceLight,
                child: const Center(
                  child: Icon(Icons.play_circle_outline, color: DesktopTheme.accent, size: 40),
                ),
              ),
            ),
            LinearProgressIndicator(
              value: item.progress.clamp(0.0, 1.0),
              backgroundColor: DesktopTheme.surfaceLight,
              color: DesktopTheme.accent,
              minHeight: 3,
            ),
            Padding(
              padding: const EdgeInsets.all(8.0),
              child: Text(
                item.title,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 12),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _DesktopMovieGrid extends ConsumerWidget {
  final List<Movie> movies;

  const _DesktopMovieGrid({required this.movies});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final offlineDownloads = ref.watch(offlineModeProvider).downloads;
    if (movies.isEmpty) {
      return const SliverFillRemaining(
        child: Center(
          child: Text('No movies in library', style: TextStyle(color: DesktopTheme.textMuted)),
        ),
      );
    }

    final maxExtent = UmhResponsive.gridMaxExtent(MediaQuery.sizeOf(context).width);
    return SliverGrid(
      gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
        maxCrossAxisExtent: maxExtent,
        childAspectRatio: 0.65,
        crossAxisSpacing: 16,
        mainAxisSpacing: 16,
      ),
      delegate: SliverChildBuilderDelegate(
        (context, index) {
          final movie = movies[index];
          return Card(
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              onTap: () {
                final startSec = movie.watchProgress > 0.03 && movie.watchProgress < 0.92
                    ? (movie.watchProgress * movie.durationSeconds).round()
                    : 0;
                Navigator.of(context).push(
                  MaterialPageRoute(
                    builder: (_) => DesktopPlayerScreen(
                      mediaId: movie.id,
                      title: movie.title,
                      startPositionSeconds: startSec,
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
                    color: DesktopTheme.surfaceLight,
                    child: Stack(
                      children: [
                        const Center(
                          child: Icon(Icons.movie, size: 48, color: DesktopTheme.textMuted),
                        ),
                        if (movie.isHdr)
                          Positioned(
                            top: 8,
                            left: 8,
                            child: Container(
                              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                              decoration: BoxDecoration(
                                color: Colors.black.withAlpha(200),
                                borderRadius: BorderRadius.circular(4),
                                border: Border.all(color: DesktopTheme.accent, width: 0.8),
                              ),
                              child: const Text(
                                '4K HDR',
                                style: TextStyle(
                                  color: DesktopTheme.accent,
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
                  padding: const EdgeInsets.all(10.0),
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
                          color: DesktopTheme.textPrimary,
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
                              style: const TextStyle(fontSize: 11, color: DesktopTheme.textMuted),
                            ),
                          ),
                          Builder(
                            builder: (_) {
                              final dl = offlineDownloads
                                  .cast<OfflineDownloadItem?>()
                                  .firstWhere((d) => d?.mediaId == movie.id, orElse: () => null);
                              final isReady = dl?.status == DownloadStatus.completed;
                              return InkWell(
                                borderRadius: BorderRadius.circular(4),
                                onTap: () {
                                  if (isReady) {
                                    ref.read(offlineModeProvider.notifier).deleteDownload(movie.id);
                                  } else {
                                    ref.read(offlineModeProvider.notifier).enqueueDownload(
                                          mediaId: movie.id,
                                          title: movie.title,
                                          totalBytes: 0,
                                        );
                                  }
                                },
                                child: Tooltip(
                                  message: isReady ? 'Remove Offline Copy' : 'Download Offline',
                                  child: Icon(
                                    isReady
                                        ? Icons.offline_pin
                                        : Icons.download_for_offline_outlined,
                                    size: 16,
                                    color: isReady
                                        ? DesktopTheme.accent
                                        : DesktopTheme.textMuted,
                                  ),
                                ),
                              );
                            },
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
        },
        childCount: movies.length,
      ),
    );
  }
}

class _DesktopSeriesGrid extends StatelessWidget {
  final List<Series> seriesList;

  const _DesktopSeriesGrid({required this.seriesList});

  @override
  Widget build(BuildContext context) {
    if (seriesList.isEmpty) {
      return const SliverFillRemaining(
        child: Center(
          child: Text('No series in library', style: TextStyle(color: DesktopTheme.textMuted)),
        ),
      );
    }

    final maxExtent = UmhResponsive.gridMaxExtent(MediaQuery.sizeOf(context).width);
    return SliverGrid(
      gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
        maxCrossAxisExtent: maxExtent,
        childAspectRatio: 0.65,
        crossAxisSpacing: 16,
        mainAxisSpacing: 16,
      ),
      delegate: SliverChildBuilderDelegate(
        (context, index) {
          final s = seriesList[index];
          return Card(
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              onTap: () {
                final firstEp = s.seasons.isNotEmpty && s.seasons.first.episodes.isNotEmpty
                    ? s.seasons.first.episodes.first
                    : null;
                Navigator.of(context).push(
                  MaterialPageRoute(
                    builder: (_) => DesktopPlayerScreen(
                      mediaId: firstEp?.id ?? s.id,
                      title: firstEp != null ? '${s.title} • ${firstEp.title}' : s.title,
                      durationSeconds: firstEp?.durationSeconds ?? 0,
                    ),
                  ),
                );
              },
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                Expanded(
                  child: Container(
                    color: DesktopTheme.surfaceLight,
                    child: const Center(
                      child: Icon(Icons.tv, size: 48, color: DesktopTheme.textMuted),
                    ),
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.all(10.0),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        s.title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: const TextStyle(fontWeight: FontWeight.bold, fontSize: 13),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        '${s.seasonsCount} Season${s.seasonsCount > 1 ? 's' : ''}',
                        style: const TextStyle(fontSize: 11, color: DesktopTheme.textMuted),
                      ),
                    ],
                  ),
                ),
                ],
              ),
            ),
          );
        },
        childCount: seriesList.length,
      ),
    );
  }
}
