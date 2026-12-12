import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../api/api_client.dart';
import '../cache/cache_repository.dart';
import '../models/media.dart';
import 'providers.dart';

class MediaState {
  final List<Movie> movies;
  final List<Series> series;
  final List<AudioTrack> tracks;
  final List<Photo> photos;
  final PhotoTimeline? photoTimeline;
  final List<ContinueWatchingItem> continueWatching;
  final List<NextUpItem> nextUp;
  final MediaDomain selectedDomain;
  final String? selectedGenre;
  final String searchQuery;
  final bool isLoading;
  final String? errorMessage;
  final ScannerProgress? scannerProgress;

  const MediaState({
    this.movies = const [],
    this.series = const [],
    this.tracks = const [],
    this.photos = const [],
    this.photoTimeline,
    this.continueWatching = const [],
    this.nextUp = const [],
    this.selectedDomain = MediaDomain.movies,
    this.selectedGenre,
    this.searchQuery = '',
    this.isLoading = false,
    this.errorMessage,
    this.scannerProgress,
  });

  MediaState copyWith({
    List<Movie>? movies,
    List<Series>? series,
    List<AudioTrack>? tracks,
    List<Photo>? photos,
    PhotoTimeline? photoTimeline,
    List<ContinueWatchingItem>? continueWatching,
    List<NextUpItem>? nextUp,
    MediaDomain? selectedDomain,
    String? selectedGenre,
    String? searchQuery,
    bool? isLoading,
    String? errorMessage,
    ScannerProgress? scannerProgress,
    bool clearGenre = false,
    bool clearError = false,
  }) {
    return MediaState(
      movies: movies ?? this.movies,
      series: series ?? this.series,
      tracks: tracks ?? this.tracks,
      photos: photos ?? this.photos,
      photoTimeline: photoTimeline ?? this.photoTimeline,
      continueWatching: continueWatching ?? this.continueWatching,
      nextUp: nextUp ?? this.nextUp,
      selectedDomain: selectedDomain ?? this.selectedDomain,
      selectedGenre: clearGenre ? null : (selectedGenre ?? this.selectedGenre),
      searchQuery: searchQuery ?? this.searchQuery,
      isLoading: isLoading ?? this.isLoading,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
      scannerProgress: scannerProgress ?? this.scannerProgress,
    );
  }
}

class MediaNotifier extends Notifier<MediaState> {
  ApiClient get apiClient => ref.read(apiClientProvider);
  OfflineCacheRepository get cacheRepository => ref.read(cacheRepositoryProvider);

  @override
  MediaState build() {
    return const MediaState();
  }

  Future<void> loadAll() async {
    state = state.copyWith(isLoading: true, clearError: true);
    try {
      final movies = await apiClient.getMovies(
        genre: state.selectedGenre,
        search: state.searchQuery.isNotEmpty ? state.searchQuery : null,
      );
      final series = await apiClient.getSeries(
        genre: state.selectedGenre,
        search: state.searchQuery.isNotEmpty ? state.searchQuery : null,
      );
      final continueWatching = await apiClient.getContinueWatching();
      final nextUp = await apiClient.getNextUp();
      final tracks = await apiClient
          .getTracks(search: state.searchQuery.isNotEmpty ? state.searchQuery : null)
          .catchError((_) => <AudioTrack>[]);
      final timeline = await apiClient
          .getPhotoTimeline()
          .then<PhotoTimeline?>((t) => t)
          .catchError((_) => null);
      final photos = timeline != null
          ? timeline.photos
          : await apiClient.getPhotos().catchError((_) => <Photo>[]);

      await cacheRepository.cacheMovies(movies);
      await cacheRepository.cacheSeries(series);

      state = state.copyWith(
        movies: movies,
        series: series,
        tracks: tracks,
        photos: photos,
        photoTimeline: timeline,
        continueWatching: continueWatching,
        nextUp: nextUp,
        isLoading: false,
      );
    } catch (e) {
      // Offline fallback: load cached movies and series
      final cachedMovies = await cacheRepository.getCachedMovies();
      final cachedSeries = await cacheRepository.getCachedSeries();

      state = state.copyWith(
        movies: cachedMovies,
        series: cachedSeries,
        isLoading: false,
        errorMessage: cachedMovies.isEmpty && cachedSeries.isEmpty ? e.toString() : null,
      );
    }
  }

  void selectDomain(MediaDomain domain) {
    state = state.copyWith(selectedDomain: domain);
  }

  void setSelectedGenre(String? genre) {
    if (genre == null) {
      state = state.copyWith(clearGenre: true);
    } else {
      state = state.copyWith(selectedGenre: genre);
    }
    loadAll();
  }

  void setSearchQuery(String query) {
    state = state.copyWith(searchQuery: query);
    loadAll();
  }

  Future<void> reportProgress({
    required String mediaId,
    required int positionSeconds,
    required int durationSeconds,
  }) async {
    await cacheRepository.recordWatchProgress(mediaId, positionSeconds, durationSeconds);
    try {
      await apiClient.reportWatchProgress(
        mediaId: mediaId,
        positionSeconds: positionSeconds,
        durationSeconds: durationSeconds,
      );
      await cacheRepository.clearPendingWatchProgress(mediaId);
    } catch (_) {
      // Kept in offline cache pending synchronization
    }
  }

  Future<void> triggerScan({bool deep = false}) async {
    try {
      await apiClient.triggerScan(deep: deep);
      final progress = await apiClient.getScanStatus();
      state = state.copyWith(scannerProgress: progress);
    } catch (e) {
      state = state.copyWith(errorMessage: e.toString());
    }
  }

  Future<void> refreshScanStatus() async {
    try {
      final progress = await apiClient.getScanStatus();
      state = state.copyWith(scannerProgress: progress);
    } catch (_) {}
  }
}
