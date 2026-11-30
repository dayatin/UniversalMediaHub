enum MediaDomain {
  movies,
  series,
  music,
  photos;

  static MediaDomain fromString(String domain) {
    switch (domain.toLowerCase()) {
      case 'movies':
      case 'movie':
        return MediaDomain.movies;
      case 'series':
      case 'tv':
      case 'show':
        return MediaDomain.series;
      case 'music':
      case 'tracks':
        return MediaDomain.music;
      case 'photos':
      case 'photo':
        return MediaDomain.photos;
      default:
        return MediaDomain.movies;
    }
  }

  String toJson() => name;
}

enum PlaybackState {
  unplayed,
  inProgress,
  completed;

  static PlaybackState fromString(String state) {
    switch (state.toLowerCase().replaceAll('_', '')) {
      case 'unplayed':
        return PlaybackState.unplayed;
      case 'inprogress':
        return PlaybackState.inProgress;
      case 'completed':
        return PlaybackState.completed;
      default:
        return PlaybackState.unplayed;
    }
  }

  static PlaybackState fromProgress(double ratio) {
    if (ratio <= 0.03) return PlaybackState.unplayed;
    if (ratio >= 0.92) return PlaybackState.completed;
    return PlaybackState.inProgress;
  }
}

class Movie {
  final String id;
  final String title;
  final int? releaseYear;
  final String? overview;
  final String? posterPath;
  final String? backdropPath;
  final int durationSeconds;
  final double? communityRating;
  final String? contentRating;
  final List<String> genres;
  final String resolution;
  final bool isHdr;
  final double watchProgress;
  final DateTime createdAt;

  const Movie({
    required this.id,
    required this.title,
    this.releaseYear,
    this.overview,
    this.posterPath,
    this.backdropPath,
    required this.durationSeconds,
    this.communityRating,
    this.contentRating,
    required this.genres,
    required this.resolution,
    required this.isHdr,
    this.watchProgress = 0.0,
    required this.createdAt,
  });

  factory Movie.fromJson(Map<String, dynamic> json) {
    return Movie(
      id: json['id'] as String,
      title: json['title'] as String,
      releaseYear: json['release_year'] as int? ?? json['releaseYear'] as int?,
      overview: json['overview'] as String?,
      posterPath: json['poster_path'] as String? ?? json['posterPath'] as String?,
      backdropPath: json['backdrop_path'] as String? ?? json['backdropPath'] as String?,
      durationSeconds: (json['duration_seconds'] ?? json['durationSeconds'] ?? 0) as int,
      communityRating: (json['community_rating'] as num?)?.toDouble() ??
          (json['communityRating'] as num?)?.toDouble(),
      contentRating: json['content_rating'] as String? ?? json['contentRating'] as String?,
      genres: (json['genres'] as List<dynamic>? ?? []).map((e) => e.toString()).toList(),
      resolution: json['resolution'] as String? ?? '1080p',
      isHdr: json['is_hdr'] as bool? ?? json['isHdr'] as bool? ?? false,
      watchProgress: (json['watch_progress'] as num?)?.toDouble() ??
          (json['watchProgress'] as num?)?.toDouble() ??
          0.0,
      createdAt: json['created_at'] != null
          ? DateTime.parse(json['created_at'] as String)
          : DateTime.now(),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'title': title,
        'release_year': releaseYear,
        'overview': overview,
        'poster_path': posterPath,
        'backdrop_path': backdropPath,
        'duration_seconds': durationSeconds,
        'community_rating': communityRating,
        'content_rating': contentRating,
        'genres': genres,
        'resolution': resolution,
        'is_hdr': isHdr,
        'watch_progress': watchProgress,
        'created_at': createdAt.toIso8601String(),
      };
}

class Episode {
  final String id;
  final String seriesId;
  final int seasonNumber;
  final int episodeNumber;
  final String title;
  final String? overview;
  final String? thumbnailPath;
  final int durationSeconds;
  final double watchProgress;

  const Episode({
    required this.id,
    required this.seriesId,
    required this.seasonNumber,
    required this.episodeNumber,
    required this.title,
    this.overview,
    this.thumbnailPath,
    required this.durationSeconds,
    this.watchProgress = 0.0,
  });

  factory Episode.fromJson(Map<String, dynamic> json) {
    return Episode(
      id: json['id'] as String,
      seriesId: json['series_id'] as String? ?? json['seriesId'] as String? ?? '',
      seasonNumber: (json['season_number'] ?? json['seasonNumber'] ?? 1) as int,
      episodeNumber: (json['episode_number'] ?? json['episodeNumber'] ?? 1) as int,
      title: json['title'] as String,
      overview: json['overview'] as String?,
      thumbnailPath: json['thumbnail_path'] as String? ?? json['thumbnailPath'] as String?,
      durationSeconds: (json['duration_seconds'] ?? json['durationSeconds'] ?? 0) as int,
      watchProgress: (json['watch_progress'] as num?)?.toDouble() ??
          (json['watchProgress'] as num?)?.toDouble() ??
          0.0,
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'series_id': seriesId,
        'season_number': seasonNumber,
        'episode_number': episodeNumber,
        'title': title,
        'overview': overview,
        'thumbnail_path': thumbnailPath,
        'duration_seconds': durationSeconds,
        'watch_progress': watchProgress,
      };
}

class Season {
  final int seasonNumber;
  final String? name;
  final List<Episode> episodes;

  const Season({
    required this.seasonNumber,
    this.name,
    required this.episodes,
  });

  factory Season.fromJson(Map<String, dynamic> json) {
    final rawEpisodes = json['episodes'] as List<dynamic>? ?? [];
    return Season(
      seasonNumber: (json['season_number'] ?? json['seasonNumber'] ?? 1) as int,
      name: json['name'] as String?,
      episodes: rawEpisodes.map((e) => Episode.fromJson(e as Map<String, dynamic>)).toList(),
    );
  }
}

class Series {
  final String id;
  final String title;
  final int? firstAirYear;
  final String? overview;
  final String? posterPath;
  final String? backdropPath;
  final List<String> genres;
  final int seasonsCount;
  final List<Season> seasons;
  final DateTime createdAt;

  const Series({
    required this.id,
    required this.title,
    this.firstAirYear,
    this.overview,
    this.posterPath,
    this.backdropPath,
    required this.genres,
    required this.seasonsCount,
    this.seasons = const [],
    required this.createdAt,
  });

  factory Series.fromJson(Map<String, dynamic> json) {
    final rawSeasons = json['seasons'] as List<dynamic>? ?? [];
    return Series(
      id: json['id'] as String,
      title: json['title'] as String,
      firstAirYear: json['first_air_year'] as int? ?? json['firstAirYear'] as int?,
      overview: json['overview'] as String?,
      posterPath: json['poster_path'] as String? ?? json['posterPath'] as String?,
      backdropPath: json['backdrop_path'] as String? ?? json['backdropPath'] as String?,
      genres: (json['genres'] as List<dynamic>? ?? []).map((e) => e.toString()).toList(),
      seasonsCount: (json['seasons_count'] ?? json['seasonsCount'] ?? 1) as int,
      seasons: rawSeasons.map((s) => Season.fromJson(s as Map<String, dynamic>)).toList(),
      createdAt: json['created_at'] != null
          ? DateTime.parse(json['created_at'] as String)
          : DateTime.now(),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'title': title,
        'first_air_year': firstAirYear,
        'overview': overview,
        'poster_path': posterPath,
        'backdrop_path': backdropPath,
        'genres': genres,
        'seasons_count': seasonsCount,
        'created_at': createdAt.toIso8601String(),
      };
}

class AudioTrack {
  final String id;
  final String title;
  final String artist;
  final String album;
  final int trackNumber;
  final int durationSeconds;
  final String? coverArtPath;

  const AudioTrack({
    required this.id,
    required this.title,
    required this.artist,
    required this.album,
    required this.trackNumber,
    required this.durationSeconds,
    this.coverArtPath,
  });

  factory AudioTrack.fromJson(Map<String, dynamic> json) {
    return AudioTrack(
      id: json['id'] as String,
      title: json['title'] as String,
      artist: json['artist'] as String,
      album: json['album'] as String,
      trackNumber: (json['track_number'] ?? json['trackNumber'] ?? 1) as int,
      durationSeconds: (json['duration_seconds'] ?? json['durationSeconds'] ?? 0) as int,
      coverArtPath: json['cover_art_path'] as String? ?? json['coverArtPath'] as String?,
    );
  }
}

class Photo {
  final String id;
  final String filename;
  final int width;
  final int height;
  final String? thumbnailPath;
  final DateTime takenAt;

  const Photo({
    required this.id,
    required this.filename,
    required this.width,
    required this.height,
    this.thumbnailPath,
    required this.takenAt,
  });

  factory Photo.fromJson(Map<String, dynamic> json) {
    return Photo(
      id: json['id'] as String,
      filename: json['filename'] as String,
      width: (json['width'] ?? 0) as int,
      height: (json['height'] ?? 0) as int,
      thumbnailPath: json['thumbnail_path'] as String? ?? json['thumbnailPath'] as String?,
      takenAt: json['taken_at'] != null
          ? DateTime.parse(json['taken_at'] as String)
          : DateTime.now(),
    );
  }
}

class ContinueWatchingItem {
  final String mediaId;
  final String title;
  final String domain;
  final String? subtitle;
  final String? posterPath;
  final double progress;
  final int positionSeconds;
  final int durationSeconds;
  final DateTime lastWatchedAt;

  const ContinueWatchingItem({
    required this.mediaId,
    required this.title,
    required this.domain,
    this.subtitle,
    this.posterPath,
    required this.progress,
    required this.positionSeconds,
    required this.durationSeconds,
    required this.lastWatchedAt,
  });

  factory ContinueWatchingItem.fromJson(Map<String, dynamic> json) {
    return ContinueWatchingItem(
      mediaId: json['media_id'] as String? ?? json['mediaId'] as String,
      title: json['title'] as String,
      domain: json['domain'] as String? ?? 'movies',
      subtitle: json['subtitle'] as String?,
      posterPath: json['poster_path'] as String? ?? json['posterPath'] as String?,
      progress: (json['progress'] as num?)?.toDouble() ?? 0.0,
      positionSeconds: (json['position_seconds'] ?? json['positionSeconds'] ?? 0) as int,
      durationSeconds: (json['duration_seconds'] ?? json['durationSeconds'] ?? 0) as int,
      lastWatchedAt: json['last_watched_at'] != null
          ? DateTime.parse(json['last_watched_at'] as String)
          : DateTime.now(),
    );
  }
}

class NextUpItem {
  final String episodeId;
  final String seriesId;
  final String seriesTitle;
  final String episodeTitle;
  final int seasonNumber;
  final int episodeNumber;
  final String? thumbnailPath;
  final int durationSeconds;

  const NextUpItem({
    required this.episodeId,
    required this.seriesId,
    required this.seriesTitle,
    required this.episodeTitle,
    required this.seasonNumber,
    required this.episodeNumber,
    this.thumbnailPath,
    required this.durationSeconds,
  });

  factory NextUpItem.fromJson(Map<String, dynamic> json) {
    return NextUpItem(
      episodeId: json['episode_id'] as String? ?? json['episodeId'] as String,
      seriesId: json['series_id'] as String? ?? json['seriesId'] as String,
      seriesTitle: json['series_title'] as String? ?? json['seriesTitle'] as String,
      episodeTitle: json['episode_title'] as String? ?? json['episodeTitle'] as String,
      seasonNumber: (json['season_number'] ?? json['seasonNumber'] ?? 1) as int,
      episodeNumber: (json['episode_number'] ?? json['episodeNumber'] ?? 1) as int,
      thumbnailPath: json['thumbnail_path'] as String? ?? json['thumbnailPath'] as String?,
      durationSeconds: (json['duration_seconds'] ?? json['durationSeconds'] ?? 0) as int,
    );
  }
}

class ScannerProgress {
  final bool isScanning;
  final String? currentRoot;
  final int filesDiscovered;
  final int filesProcessed;
  final int errorsCount;
  final List<String> quarantineList;

  const ScannerProgress({
    required this.isScanning,
    this.currentRoot,
    required this.filesDiscovered,
    required this.filesProcessed,
    required this.errorsCount,
    this.quarantineList = const [],
  });

  factory ScannerProgress.fromJson(Map<String, dynamic> json) {
    return ScannerProgress(
      isScanning: json['is_scanning'] as bool? ?? json['isScanning'] as bool? ?? false,
      currentRoot: json['current_root'] as String? ?? json['currentRoot'] as String?,
      filesDiscovered: (json['files_discovered'] ?? json['filesDiscovered'] ?? 0) as int,
      filesProcessed: (json['files_processed'] ?? json['filesProcessed'] ?? 0) as int,
      errorsCount: (json['errors_count'] ?? json['errorsCount'] ?? 0) as int,
      quarantineList: (json['quarantine_list'] as List<dynamic>? ?? []).map((e) => e.toString()).toList(),
    );
  }
}
