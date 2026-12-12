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
  final String? fileId;
  final String title;
  final String artist;
  final String? albumArtist;
  final String album;
  final int trackNumber;
  final int discNumber;
  final int durationSeconds;
  final int? releaseYear;
  final List<String> genres;
  final String? coverArtPath;
  final int? bitrateKbps;
  final int? sampleRateHz;

  const AudioTrack({
    required this.id,
    this.fileId,
    required this.title,
    required this.artist,
    this.albumArtist,
    required this.album,
    required this.trackNumber,
    this.discNumber = 1,
    required this.durationSeconds,
    this.releaseYear,
    this.genres = const [],
    this.coverArtPath,
    this.bitrateKbps,
    this.sampleRateHz,
  });

  factory AudioTrack.fromJson(Map<String, dynamic> json) {
    return AudioTrack(
      id: json['id'] as String,
      fileId: json['file_id'] as String? ?? json['fileId'] as String?,
      title: json['title'] as String? ?? 'Unknown Track',
      artist: json['artist'] as String? ?? 'Unknown Artist',
      albumArtist: json['album_artist'] as String? ?? json['albumArtist'] as String?,
      album: json['album'] as String? ?? 'Unknown Album',
      trackNumber: ((json['track_number'] ?? json['trackNumber'] ?? 1) as num).toInt(),
      discNumber: ((json['disc_number'] ?? json['discNumber'] ?? 1) as num).toInt(),
      durationSeconds: ((json['duration_secs'] ?? json['duration_seconds'] ?? json['durationSeconds'] ?? 0) as num).toInt(),
      releaseYear: (json['release_year'] as num?)?.toInt() ?? (json['releaseYear'] as num?)?.toInt(),
      genres: (json['genres'] as List<dynamic>? ?? []).map((e) => e.toString()).toList(),
      coverArtPath: json['cover_path'] as String? ?? json['cover_art_path'] as String? ?? json['coverArtPath'] as String?,
      bitrateKbps: (json['bitrate_kbps'] as num?)?.toInt() ?? (json['bitrateKbps'] as num?)?.toInt(),
      sampleRateHz: (json['sample_rate_hz'] as num?)?.toInt() ?? (json['sampleRateHz'] as num?)?.toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'file_id': fileId,
        'title': title,
        'artist': artist,
        'album_artist': albumArtist,
        'album': album,
        'track_number': trackNumber,
        'disc_number': discNumber,
        'duration_secs': durationSeconds,
        'release_year': releaseYear,
        'genres': genres,
        'cover_path': coverArtPath,
        'bitrate_kbps': bitrateKbps,
        'sample_rate_hz': sampleRateHz,
      };
}

class Photo {
  final String id;
  final String? fileId;
  final String filename;
  final int width;
  final int height;
  final String? cameraMake;
  final String? cameraModel;
  final bool hasGps;
  final double? gpsLatitude;
  final double? gpsLongitude;
  final String? thumbnailPath;
  final DateTime takenAt;

  const Photo({
    required this.id,
    this.fileId,
    required this.filename,
    required this.width,
    required this.height,
    this.cameraMake,
    this.cameraModel,
    this.hasGps = false,
    this.gpsLatitude,
    this.gpsLongitude,
    this.thumbnailPath,
    required this.takenAt,
  });

  factory Photo.fromJson(Map<String, dynamic> json) {
    final rawDate = json['date_taken'] as String? ?? json['taken_at'] as String?;
    return Photo(
      id: json['id'] as String,
      fileId: json['file_id'] as String? ?? json['fileId'] as String?,
      filename: (json['filename'] as String?) ?? (json['title'] as String?) ?? 'photo.jpg',
      width: ((json['width'] ?? 0) as num).toInt(),
      height: ((json['height'] ?? 0) as num).toInt(),
      cameraMake: json['camera_make'] as String? ?? json['cameraMake'] as String?,
      cameraModel: json['camera_model'] as String? ?? json['cameraModel'] as String?,
      hasGps: json['has_gps'] as bool? ?? json['hasGps'] as bool? ?? false,
      gpsLatitude: (json['gps_latitude'] as num?)?.toDouble(),
      gpsLongitude: (json['gps_longitude'] as num?)?.toDouble(),
      thumbnailPath: json['thumbnail_path'] as String? ?? json['thumbnailPath'] as String?,
      takenAt: rawDate != null && rawDate.isNotEmpty
          ? (DateTime.tryParse(rawDate.replaceAll(':', '-').length >= 10 && rawDate.contains(' ')
                  ? rawDate.replaceFirst(':', '-').replaceFirst(':', '-')
                  : rawDate) ??
              DateTime.now())
          : DateTime.now(),
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'file_id': fileId,
        'title': filename,
        'filename': filename,
        'width': width,
        'height': height,
        'camera_make': cameraMake,
        'camera_model': cameraModel,
        'has_gps': hasGps,
        'gps_latitude': gpsLatitude,
        'gps_longitude': gpsLongitude,
        'thumbnail_path': thumbnailPath,
        'date_taken': takenAt.toIso8601String(),
      };
}

class PhotoTimelineBucket {
  final String key;
  final int year;
  final int month;
  final int day;
  final String label;
  final String monthKey;
  final int count;
  final int startIndex;

  const PhotoTimelineBucket({
    required this.key,
    required this.year,
    required this.month,
    required this.day,
    required this.label,
    required this.monthKey,
    required this.count,
    required this.startIndex,
  });

  factory PhotoTimelineBucket.fromJson(Map<String, dynamic> json) {
    return PhotoTimelineBucket(
      key: json['key'] as String? ?? '',
      year: ((json['year'] ?? 1970) as num).toInt(),
      month: ((json['month'] ?? 1) as num).toInt(),
      day: ((json['day'] ?? 1) as num).toInt(),
      label: json['label'] as String? ?? '',
      monthKey: json['month_key'] as String? ?? json['monthKey'] as String? ?? '',
      count: ((json['count'] ?? 0) as num).toInt(),
      startIndex: ((json['start_index'] ?? json['startIndex'] ?? 0) as num).toInt(),
    );
  }
}

class PhotoTimeline {
  final int total;
  final int gpsCount;
  final List<PhotoTimelineBucket> buckets;
  final List<Photo> photos;

  const PhotoTimeline({
    required this.total,
    required this.gpsCount,
    required this.buckets,
    required this.photos,
  });

  factory PhotoTimeline.fromJson(Map<String, dynamic> json) {
    final rawBuckets = json['buckets'] as List<dynamic>? ?? [];
    final rawPhotos = json['photos'] as List<dynamic>? ?? [];
    return PhotoTimeline(
      total: ((json['total'] ?? rawPhotos.length) as num).toInt(),
      gpsCount: ((json['gps_count'] ?? json['gpsCount'] ?? 0) as num).toInt(),
      buckets: rawBuckets.map((b) => PhotoTimelineBucket.fromJson(b as Map<String, dynamic>)).toList(),
      photos: rawPhotos.map((p) => Photo.fromJson(p as Map<String, dynamic>)).toList(),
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
