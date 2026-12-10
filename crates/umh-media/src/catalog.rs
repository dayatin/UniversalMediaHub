//! Media library catalog indexing, title normalization, and multi-version grouping engine.
//!
//! Governed by: FR-MED-001, FR-MED-002, FR-MED-005, FR-MED-006, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use crate::models::{Book, Movie, PersonalVideo, Photo, Series, Track};
use crate::taxonomy::Genre;
use std::collections::HashMap;

/// Leading definite and indefinite articles across multiple languages stripped during sort title generation.
const LEADING_ARTICLES: &[&str] = &[
    "the ", "a ", "an ", // English
    "der ", "die ", "das ", // German
    "le ", "la ", "les ", // French
    "el ", "los ", "las ", // Spanish
    "il ", "lo ", "gli ", // Italian
];

/// Normalizes leading articles for natural alphabetical sorting.
///
/// Example: `"The Matrix"` → `"Matrix, The"`
pub fn generate_sort_title(title: &str) -> String {
    let trimmed = title.trim();
    let lower = trimmed.to_lowercase();

    for &article in LEADING_ARTICLES {
        if lower.starts_with(article) {
            let article_len = article.len();
            let base = &trimmed[article_len..].trim();
            let art = &trimmed[..article_len].trim();
            return format!("{base}, {art}");
        }
    }

    // Special case for French l' or d'
    if lower.starts_with("l'") || lower.starts_with("d'") {
        let base = &trimmed[2..].trim();
        let art = &trimmed[..2];
        return format!("{base}, {art}");
    }

    trimmed.to_string()
}

/// Sanitizes raw filenames, stripping standard release scene junk, codecs, and tags.
///
/// Example: `"Inception.2010.2160p.UHD.HDR.x265.DTS-HD.MA-GROUP.mkv"` → `"Inception (2010)"`
pub fn sanitize_title(raw: &str) -> String {
    // Strip file extension if present
    let stem = if let Some(idx) = raw.rfind('.') {
        if idx > 0 && raw.len() - idx <= 5 {
            &raw[..idx]
        } else {
            raw
        }
    } else {
        raw
    };

    // Replace dots, underscores with spaces
    let mut cleaned = stem.replace(['.', '_'], " ");

    // Common release tags to truncate at
    let stop_tags = [
        " 2160p", " 1080p", " 720p", " 480p", " 4k", " 8k", " uhd", " hdr", " hdr10", " dolby",
        " dovi", " x264", " x265", " h264", " h265", " hevc", " av1", " bluray", " bdrip",
        " webrip", " web-dl", " webdl", " hdrip", " dts", " truehd", " aac", " repack", " proper",
        " remux", " sdr",
    ];

    let lower = cleaned.to_lowercase();
    let mut earliest_idx = cleaned.len();

    for tag in stop_tags {
        if let Some(pos) = lower.find(tag) {
            if pos < earliest_idx {
                earliest_idx = pos;
            }
        }
    }

    cleaned.truncate(earliest_idx);

    // Collapse multiple consecutive spaces
    let mut result = String::with_capacity(cleaned.len());
    let mut last_was_space = false;
    for ch in cleaned.chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                result.push(' ');
                last_was_space = true;
            }
        } else {
            result.push(ch);
            last_was_space = false;
        }
    }

    result.trim().to_string()
}

/// Detects special media edition tags from filename or directory naming.
pub fn detect_edition(name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    if lower.contains("director's cut") || lower.contains("directors cut") || lower.contains("dc") {
        Some("Director's Cut".to_string())
    } else if lower.contains("extended cut")
        || lower.contains("extended edition")
        || lower.contains("extended")
    {
        Some("Extended Edition".to_string())
    } else if lower.contains("theatrical cut") || lower.contains("theatrical") {
        Some("Theatrical Cut".to_string())
    } else if lower.contains("unrated") {
        Some("Unrated".to_string())
    } else if lower.contains("remastered") {
        Some("Remastered".to_string())
    } else if lower.contains("special edition") {
        Some("Special Edition".to_string())
    } else if lower.contains("criterion") {
        Some("Criterion Collection".to_string())
    } else if lower.contains("imax") {
        Some("IMAX Edition".to_string())
    } else {
        None
    }
}

/// Parses television season and episode numbers from standard scene and P2P filenames.
///
/// Returns `Some((season, start_episode, end_episode_if_multi))`
///
/// Supported patterns:
/// - `S02E05` → `Some((2, 5, None))`
/// - `S01E01-E02` or `S01E01-02` → `Some((1, 1, Some(2)))`
/// - `2x04` → `Some((2, 4, None))`
pub fn parse_episode_numbers(name: &str) -> Option<(u32, u32, Option<u32>)> {
    let lower = name.to_lowercase();
    let bytes = lower.as_bytes();
    let len = bytes.len();

    // Pattern 1: sXXeYY or sXXeYY-eZZ
    for i in 0..len {
        if bytes[i] == b's' && i + 1 < len && bytes[i + 1].is_ascii_digit() {
            // Parse season
            let mut s_end = i + 1;
            while s_end < len && bytes[s_end].is_ascii_digit() {
                s_end += 1;
            }
            if s_end < len
                && bytes[s_end] == b'e'
                && s_end + 1 < len
                && bytes[s_end + 1].is_ascii_digit()
            {
                let season: u32 = lower[i + 1..s_end].parse().ok()?;

                let e_start = s_end + 1;
                let mut e_end = e_start;
                while e_end < len && bytes[e_end].is_ascii_digit() {
                    e_end += 1;
                }
                let ep_start: u32 = lower[e_start..e_end].parse().ok()?;

                // Check for multi-episode suffix (e.g. -E02 or -02)
                let mut ep_end: Option<u32> = None;
                if e_end < len && bytes[e_end] == b'-' {
                    let mut next_start = e_end + 1;
                    if next_start < len && bytes[next_start] == b'e' {
                        next_start += 1;
                    }
                    let mut next_end = next_start;
                    while next_end < len && bytes[next_end].is_ascii_digit() {
                        next_end += 1;
                    }
                    if next_end > next_start {
                        if let Ok(end_num) = lower[next_start..next_end].parse::<u32>() {
                            if end_num > ep_start {
                                ep_end = Some(end_num);
                            }
                        }
                    }
                }

                return Some((season, ep_start, ep_end));
            }
        }

        // Pattern 2: 1x04
        if bytes[i] == b'x'
            && i > 0
            && bytes[i - 1].is_ascii_digit()
            && i + 1 < len
            && bytes[i + 1].is_ascii_digit()
        {
            let mut s_start = i - 1;
            while s_start > 0 && bytes[s_start - 1].is_ascii_digit() {
                s_start -= 1;
            }
            let season: u32 = lower[s_start..i].parse().ok()?;

            let mut e_end = i + 1;
            while e_end < len && bytes[e_end].is_ascii_digit() {
                e_end += 1;
            }
            let episode: u32 = lower[i + 1..e_end].parse().ok()?;
            return Some((season, episode, None));
        }
    }

    None
}

/// Multi-Version Grouping Engine (`FR-MED-005`).
///
/// Merges duplicate movie entries sharing identical normalized title and release year
/// into a single `Movie` entity carrying multiple `MediaVersion` streams ordered by quality.
pub fn group_movie_versions(movies: Vec<Movie>) -> Vec<Movie> {
    let mut grouped: HashMap<(String, Option<i32>), Movie> = HashMap::new();

    for mut movie in movies {
        let key = (movie.sort_title.to_lowercase(), movie.release_year);

        if let Some(existing) = grouped.get_mut(&key) {
            // Append incoming versions to existing movie card
            for ver in movie.versions {
                if !existing
                    .versions
                    .iter()
                    .any(|v| v.host_id == ver.host_id && v.file_id == ver.file_id)
                {
                    existing.versions.push(ver);
                }
            }
            // Sort versions descending by quality rank, then bitrate
            existing.versions.sort_by(|a, b| {
                b.resolution
                    .cmp(&a.resolution)
                    .then_with(|| b.bitrate_kbps.cmp(&a.bitrate_kbps))
            });
        } else {
            // Ensure initial versions are sorted by quality
            movie.versions.sort_by(|a, b| {
                b.resolution
                    .cmp(&a.resolution)
                    .then_with(|| b.bitrate_kbps.cmp(&a.bitrate_kbps))
            });
            grouped.insert(key, movie);
        }
    }

    let mut result: Vec<Movie> = grouped.into_values().collect();
    result.sort_by(|a, b| a.sort_title.cmp(&b.sort_title));
    result
}

/// In-memory catalog repository managing media entities across multi-host libraries.
#[derive(Debug, Default)]
pub struct MediaCatalog {
    movies: HashMap<String, Movie>,
    series: HashMap<String, Series>,
    tracks: HashMap<String, Track>,
    photos: HashMap<String, Photo>,
    videos: HashMap<String, PersonalVideo>,
    books: HashMap<String, Book>,
}

impl MediaCatalog {
    /// Creates a new empty media catalog.
    pub fn new() -> Self {
        Self::default()
    }

    // --- Movies ---

    /// Inserts or updates a movie entry.
    pub fn insert_movie(&mut self, movie: Movie) {
        self.movies.insert(movie.id.clone(), movie);
    }

    /// Consolidates all registered movie versions sharing the same title and release year (`FR-MED-005`).
    pub fn consolidate_movie_versions(&mut self) {
        let current_movies: Vec<Movie> = self.movies.drain().map(|(_, m)| m).collect();
        let grouped = group_movie_versions(current_movies);
        for movie in grouped {
            self.movies.insert(movie.id.clone(), movie);
        }
    }

    /// Fetches a movie by its unique identifier.
    pub fn get_movie(&self, id: &str) -> Option<&Movie> {
        self.movies.get(id)
    }

    /// All indexed movies.
    pub fn all_movies(&self) -> Vec<&Movie> {
        let mut list: Vec<&Movie> = self.movies.values().collect();
        list.sort_by(|a, b| a.sort_title.cmp(&b.sort_title));
        list
    }

    /// Filters movies by genre.
    pub fn movies_by_genre(&self, genre: Genre) -> Vec<&Movie> {
        self.all_movies()
            .into_iter()
            .filter(|m| m.genres.contains(&genre))
            .collect()
    }

    /// Filters movies by maximum content rating age ceiling (`FR-IAM-003`).
    pub fn movies_by_parental_rating(&self, max_age: u8) -> Vec<&Movie> {
        self.all_movies()
            .into_iter()
            .filter(|m| m.content_rating.is_allowed_for_age(max_age))
            .collect()
    }

    // --- Series ---

    /// Inserts a series entry.
    pub fn insert_series(&mut self, series: Series) {
        self.series.insert(series.id.clone(), series);
    }

    /// Fetches a series by its identifier.
    pub fn get_series(&self, id: &str) -> Option<&Series> {
        self.series.get(id)
    }

    /// All indexed series.
    pub fn all_series(&self) -> Vec<&Series> {
        let mut list: Vec<&Series> = self.series.values().collect();
        list.sort_by(|a, b| a.sort_title.cmp(&b.sort_title));
        list
    }

    // --- Music Tracks ---

    /// Inserts a music track.
    pub fn insert_track(&mut self, track: Track) {
        self.tracks.insert(track.id.clone(), track);
    }

    /// Fetches a track by identifier.
    pub fn get_track(&self, id: &str) -> Option<&Track> {
        self.tracks.get(id)
    }

    /// All tracks for a given artist.
    pub fn tracks_by_artist(&self, artist: &str) -> Vec<&Track> {
        let artist_lower = artist.to_lowercase();
        let mut list: Vec<&Track> = self
            .tracks
            .values()
            .filter(|t| {
                t.artist.to_lowercase() == artist_lower
                    || t.album_artist.as_ref().map(|a| a.to_lowercase())
                        == Some(artist_lower.clone())
            })
            .collect();
        list.sort_by_key(|t| (t.release_year.unwrap_or(0), t.disc_number, t.track_number));
        list
    }

    /// All indexed music tracks sorted by artist, album, disc, and track number.
    pub fn all_tracks(&self) -> Vec<&Track> {
        let mut list: Vec<&Track> = self.tracks.values().collect();
        list.sort_by(|a, b| {
            a.artist
                .to_lowercase()
                .cmp(&b.artist.to_lowercase())
                .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
                .then_with(|| a.disc_number.cmp(&b.disc_number))
                .then_with(|| a.track_number.cmp(&b.track_number))
        });
        list
    }

    // --- Photos ---

    /// Inserts a photograph.
    pub fn insert_photo(&mut self, photo: Photo) {
        self.photos.insert(photo.id.clone(), photo);
    }

    /// Retrieves a photograph by ID.
    #[must_use]
    pub fn get_photo(&self, photo_id: &str) -> Option<&Photo> {
        self.photos.get(photo_id)
    }

    /// Removes and returns a photograph by ID.
    pub fn remove_photo(&mut self, photo_id: &str) -> Option<Photo> {
        self.photos.remove(photo_id)
    }

    /// All photos sorted by date taken.
    pub fn all_photos(&self) -> Vec<&Photo> {
        let mut list: Vec<&Photo> = self.photos.values().collect();
        list.sort_by(|a, b| b.date_taken.cmp(&a.date_taken));
        list
    }

    // --- Personal Videos ---

    /// Inserts a personal video.
    pub fn insert_personal_video(&mut self, video: PersonalVideo) {
        self.videos.insert(video.id.clone(), video);
    }

    /// All personal videos sorted by title.
    pub fn all_personal_videos(&self) -> Vec<&PersonalVideo> {
        let mut list: Vec<&PersonalVideo> = self.videos.values().collect();
        list.sort_by(|a, b| a.title.cmp(&b.title));
        list
    }

    // --- Books ---

    /// Inserts a book publication.
    pub fn insert_book(&mut self, book: Book) {
        self.books.insert(book.id.clone(), book);
    }

    /// All indexed books sorted by title.
    pub fn all_books(&self) -> Vec<&Book> {
        let mut list: Vec<&Book> = self.books.values().collect();
        list.sort_by(|a, b| a.title.cmp(&b.title));
        list
    }

    // --- Metrics ---

    /// Total count of indexed media items across all domains.
    pub fn total_item_count(&self) -> usize {
        self.movies.len()
            + self.series.len()
            + self.tracks.len()
            + self.photos.len()
            + self.videos.len()
            + self.books.len()
    }
}
