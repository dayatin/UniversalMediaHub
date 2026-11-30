//! Integration tests for media domain classification, multi-genre taxonomies, and catalog grouping.
//!
//! Governed by: FR-MED-001, FR-MED-002, FR-MED-005, FR-MED-006, FR-IAM-003, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use umh_media::{
    detect_edition, generate_sort_title, group_movie_versions, parse_episode_numbers,
    sanitize_title, AudioChannels, AudioCodec, Book, BookFormat, CastMember, ContentRating, Genre,
    HdrFormat, MediaCatalog, MediaDomain, MediaVersion, Movie, ResolutionLabel, SubtitleCodec,
    Track,
};

#[test]
fn test_media_domain_classification_and_extensions() {
    assert_eq!(
        MediaDomain::classify_extension("mkv"),
        Some(MediaDomain::Movie)
    );
    assert_eq!(
        MediaDomain::classify_extension(".mp4"),
        Some(MediaDomain::Movie)
    );
    assert_eq!(
        MediaDomain::classify_extension("flac"),
        Some(MediaDomain::Music)
    );
    assert_eq!(
        MediaDomain::classify_extension(".mp3"),
        Some(MediaDomain::Music)
    );
    assert_eq!(
        MediaDomain::classify_extension("jpg"),
        Some(MediaDomain::Photo)
    );
    assert_eq!(
        MediaDomain::classify_extension(".CR2"),
        Some(MediaDomain::Photo)
    );
    assert_eq!(
        MediaDomain::classify_extension("epub"),
        Some(MediaDomain::Book)
    );
    assert_eq!(
        MediaDomain::classify_extension("cbz"),
        Some(MediaDomain::Book)
    );
    assert_eq!(MediaDomain::classify_extension("exe"), None);
    assert_eq!(MediaDomain::classify_extension("txt"), None);

    assert_eq!(MediaDomain::Movie.to_db_string(), "Movie");
    assert_eq!(MediaDomain::Series.to_db_string(), "Episode");
    assert_eq!(MediaDomain::Music.to_db_string(), "Track");
    assert_eq!(MediaDomain::Photo.to_db_string(), "Photo");
    assert_eq!(MediaDomain::Book.to_db_string(), "Book");
}

#[test]
fn test_genre_parsing_and_display() {
    assert_eq!(Genre::from_str_loose("Sci-Fi"), Some(Genre::SciFi));
    assert_eq!(Genre::from_str_loose("science-fiction"), Some(Genre::SciFi));
    assert_eq!(Genre::from_str_loose("hip hop"), Some(Genre::HipHop));
    assert_eq!(Genre::from_str_loose("rap"), Some(Genre::HipHop));
    assert_eq!(Genre::from_str_loose("action"), Some(Genre::Action));
    assert_eq!(Genre::from_str_loose("children"), Some(Genre::Family));
    assert_eq!(
        Genre::from_str_loose("non-fiction"),
        Some(Genre::NonFiction)
    );
    assert_eq!(Genre::from_str_loose("unknown_genre_xyz"), None);

    assert_eq!(Genre::SciFi.display_name(), "Sci-Fi");
    assert_eq!(Genre::HipHop.display_name(), "Hip-Hop");
    assert_eq!(Genre::NonFiction.display_name(), "Non-Fiction");
}

#[test]
fn test_content_rating_parental_controls() {
    let g = ContentRating::from_code("G");
    let pg = ContentRating::from_code("PG");
    let pg13 = ContentRating::from_code("PG-13");
    let r = ContentRating::from_code("R");
    let tvma = ContentRating::from_code("TV-MA");

    assert_eq!(g.recommended_min_age(), 0);
    assert_eq!(pg.recommended_min_age(), 7);
    assert_eq!(pg13.recommended_min_age(), 13);
    assert_eq!(r.recommended_min_age(), 17);
    assert_eq!(tvma.recommended_min_age(), 18);

    // Profile with age ceiling 10 (Kids / Pre-teen)
    assert!(g.is_allowed_for_age(10));
    assert!(pg.is_allowed_for_age(10));
    assert!(!pg13.is_allowed_for_age(10));
    assert!(!r.is_allowed_for_age(10));
    assert!(!tvma.is_allowed_for_age(10));

    // Profile with age ceiling 15 (Teen)
    assert!(g.is_allowed_for_age(15));
    assert!(pg13.is_allowed_for_age(15));
    assert!(!r.is_allowed_for_age(15));
    assert!(!tvma.is_allowed_for_age(15));
}

#[test]
fn test_resolution_label_dimensions_and_ordering() {
    assert_eq!(
        ResolutionLabel::from_dimensions(3840, 2160),
        ResolutionLabel::Res2160p_4K
    );
    assert_eq!(
        ResolutionLabel::from_dimensions(1920, 1080),
        ResolutionLabel::Res1080p
    );
    assert_eq!(
        ResolutionLabel::from_dimensions(1280, 720),
        ResolutionLabel::Res720p
    );
    assert_eq!(
        ResolutionLabel::from_dimensions(720, 480),
        ResolutionLabel::Res480p
    );
    assert_eq!(
        ResolutionLabel::from_dimensions(7680, 4320),
        ResolutionLabel::Res4320p_8K
    );

    assert!(ResolutionLabel::Res2160p_4K > ResolutionLabel::Res1080p);
    assert!(ResolutionLabel::Res1080p > ResolutionLabel::Res720p);
    assert!(ResolutionLabel::Res720p > ResolutionLabel::Res480p);
}

#[test]
fn test_hdr_format_parsing() {
    assert_eq!(
        HdrFormat::from_str_loose("Dolby Vision"),
        HdrFormat::DolbyVision
    );
    assert_eq!(HdrFormat::from_str_loose("dovi"), HdrFormat::DolbyVision);
    assert_eq!(HdrFormat::from_str_loose("hdr10+"), HdrFormat::Hdr10Plus);
    assert_eq!(HdrFormat::from_str_loose("smpte2084"), HdrFormat::Hdr10);
    assert_eq!(HdrFormat::from_str_loose("hlg"), HdrFormat::Hlg);
    assert_eq!(HdrFormat::from_str_loose("bt709"), HdrFormat::Sdr);

    assert!(HdrFormat::DolbyVision.is_hdr());
    assert!(HdrFormat::Hdr10.is_hdr());
    assert!(!HdrFormat::Sdr.is_hdr());
}

#[test]
fn test_audio_and_subtitle_codecs() {
    let aac = AudioCodec::from_str_loose("aac");
    let flac = AudioCodec::from_str_loose("flac");
    let dts = AudioCodec::from_str_loose("dts");
    let truehd = AudioCodec::from_str_loose("truehd");

    assert!(aac.is_browser_native());
    assert!(flac.is_browser_native());
    assert!(!dts.is_browser_native());
    assert!(!truehd.is_browser_native());

    assert_eq!(AudioChannels::from_count(2), AudioChannels::Stereo);
    assert_eq!(AudioChannels::from_count(6), AudioChannels::Surround51);
    assert_eq!(AudioChannels::from_count(8), AudioChannels::Surround71);

    let srt = SubtitleCodec::from_str_loose("subrip");
    let ass = SubtitleCodec::from_str_loose("ass");
    let pgs = SubtitleCodec::from_str_loose("pgs");

    assert!(srt.is_text_based());
    assert!(ass.is_text_based());
    assert!(pgs.is_bitmap());
    assert!(!pgs.is_text_based());
}

#[test]
fn test_title_normalization_and_sorting() {
    assert_eq!(generate_sort_title("The Matrix"), "Matrix, The");
    assert_eq!(generate_sort_title("A Beautiful Mind"), "Beautiful Mind, A");
    assert_eq!(
        generate_sort_title("An Inconvenient Truth"),
        "Inconvenient Truth, An"
    );
    assert_eq!(generate_sort_title("Der Untergang"), "Untergang, Der");
    assert_eq!(generate_sort_title("Le Samouraï"), "Samouraï, Le");
    assert_eq!(generate_sort_title("Interstellar"), "Interstellar");
}

#[test]
fn test_sanitize_title_and_edition_detection() {
    let sanitized = sanitize_title("Inception.2010.2160p.UHD.HDR.x265-GROUP.mkv");
    assert_eq!(sanitized, "Inception 2010");

    let dark_knight = sanitize_title("The.Dark.Knight.1080p.BluRay.x264.DTS.mkv");
    assert_eq!(dark_knight, "The Dark Knight");

    assert_eq!(
        detect_edition("Blade Runner (Director's Cut)"),
        Some("Director's Cut".to_string())
    );
    assert_eq!(
        detect_edition("Lord of the Rings (Extended Edition)"),
        Some("Extended Edition".to_string())
    );
    assert_eq!(
        detect_edition("Apocalypse Now (Theatrical Cut)"),
        Some("Theatrical Cut".to_string())
    );
    assert_eq!(detect_edition("Standard Release"), None);
}

#[test]
fn test_episode_number_parsing() {
    assert_eq!(
        parse_episode_numbers("Breaking.Bad.S05E14.720p.HDTV.x264.mkv"),
        Some((5, 14, None))
    );
    assert_eq!(
        parse_episode_numbers("Avatar.S01E01-E02.mkv"),
        Some((1, 1, Some(2)))
    );
    assert_eq!(
        parse_episode_numbers("Firefly.1x04.Shindig.mkv"),
        Some((1, 4, None))
    );
    assert_eq!(parse_episode_numbers("Movie.Title.2020.mkv"), None);
}

#[test]
fn test_multi_version_grouping_engine() {
    let movie_4k = Movie {
        id: "mov_dune_4k".to_string(),
        file_id: "file_dune_4k".to_string(),
        title: "Dune".to_string(),
        sort_title: "Dune".to_string(),
        original_title: None,
        release_year: Some(2021),
        duration_secs: 9300,
        overview: Some("Paul Atreides leads nomadic tribes...".to_string()),
        tagline: Some("It begins.".to_string()),
        content_rating: ContentRating::PG13,
        genres: vec![Genre::SciFi, Genre::Adventure],
        studio: Some("Warner Bros".to_string()),
        directors: vec!["Denis Villeneuve".to_string()],
        writers: vec!["Jon Spaihts".to_string()],
        cast: vec![CastMember {
            name: "Timothée Chalamet".to_string(),
            character: "Paul Atreides".to_string(),
            order: 0,
            photo_path: None,
        }],
        poster_path: Some("/posters/dune.jpg".to_string()),
        backdrop_path: Some("/backdrops/dune.jpg".to_string()),
        community_rating: Some(8.1),
        versions: vec![MediaVersion {
            version_id: "ver_4k".to_string(),
            file_id: "file_dune_4k".to_string(),
            host_id: "host_desktop".to_string(),
            resolution: ResolutionLabel::Res2160p_4K,
            width: 3840,
            height: 2160,
            video_codec: "hevc".to_string(),
            bitrate_kbps: 28_000,
            hdr: HdrFormat::DolbyVision,
            frame_rate: 23.976,
            audio_streams: vec![],
            subtitle_streams: vec![],
            edition: None,
        }],
        created_at: "2026-11-29T10:00:00Z".to_string(),
        updated_at: "2026-11-29T10:00:00Z".to_string(),
    };

    let movie_1080p = Movie {
        id: "mov_dune_1080p".to_string(),
        file_id: "file_dune_1080p".to_string(),
        title: "Dune".to_string(),
        sort_title: "Dune".to_string(),
        original_title: None,
        release_year: Some(2021),
        duration_secs: 9300,
        overview: Some("Paul Atreides leads nomadic tribes...".to_string()),
        tagline: None,
        content_rating: ContentRating::PG13,
        genres: vec![Genre::SciFi, Genre::Adventure],
        studio: None,
        directors: vec!["Denis Villeneuve".to_string()],
        writers: vec![],
        cast: vec![],
        poster_path: None,
        backdrop_path: None,
        community_rating: Some(8.1),
        versions: vec![MediaVersion {
            version_id: "ver_1080p".to_string(),
            file_id: "file_dune_1080p".to_string(),
            host_id: "host_laptop".to_string(),
            resolution: ResolutionLabel::Res1080p,
            width: 1920,
            height: 1080,
            video_codec: "h264".to_string(),
            bitrate_kbps: 8_000,
            hdr: HdrFormat::Sdr,
            frame_rate: 23.976,
            audio_streams: vec![],
            subtitle_streams: vec![],
            edition: None,
        }],
        created_at: "2026-11-29T10:00:00Z".to_string(),
        updated_at: "2026-11-29T10:00:00Z".to_string(),
    };

    // Grouping merges the 2 versions under 1 Movie card
    let grouped = group_movie_versions(vec![movie_4k, movie_1080p]);
    assert_eq!(grouped.len(), 1);

    let unified = &grouped[0];
    assert_eq!(unified.title, "Dune");
    assert_eq!(unified.versions.len(), 2);

    // Highest quality version (4K) ranks first
    assert_eq!(unified.versions[0].resolution, ResolutionLabel::Res2160p_4K);
    assert_eq!(unified.versions[1].resolution, ResolutionLabel::Res1080p);
}

#[test]
fn test_media_catalog_in_memory_repository() {
    let mut catalog = MediaCatalog::new();

    let movie = Movie {
        id: "mov_matrix".to_string(),
        file_id: "f_mat".to_string(),
        title: "The Matrix".to_string(),
        sort_title: "Matrix, The".to_string(),
        original_title: None,
        release_year: Some(1999),
        duration_secs: 8160,
        overview: Some("A computer hacker learns the truth...".to_string()),
        tagline: None,
        content_rating: ContentRating::R,
        genres: vec![Genre::SciFi, Genre::Action],
        studio: Some("Warner Bros".to_string()),
        directors: vec!["Lana Wachowski".to_string(), "Lilly Wachowski".to_string()],
        writers: vec![],
        cast: vec![],
        poster_path: None,
        backdrop_path: None,
        community_rating: Some(8.7),
        versions: vec![],
        created_at: "2026-11-29T10:00:00Z".to_string(),
        updated_at: "2026-11-29T10:00:00Z".to_string(),
    };

    catalog.insert_movie(movie);

    assert_eq!(catalog.total_item_count(), 1);
    assert!(catalog.get_movie("mov_matrix").is_some());

    // Filter by genre
    let scifi_movies = catalog.movies_by_genre(Genre::SciFi);
    assert_eq!(scifi_movies.len(), 1);

    let comedy_movies = catalog.movies_by_genre(Genre::Comedy);
    assert_eq!(comedy_movies.len(), 0);

    // Parental controls: R-rated movie filtered out for profile under 17
    let kids_view = catalog.movies_by_parental_rating(12);
    assert_eq!(kids_view.len(), 0);

    let adult_view = catalog.movies_by_parental_rating(18);
    assert_eq!(adult_view.len(), 1);

    // Music track insertion and query
    let track = Track {
        id: "trk_01".to_string(),
        file_id: "f_trk".to_string(),
        title: "Around the World".to_string(),
        artist: "Daft Punk".to_string(),
        album_artist: Some("Daft Punk".to_string()),
        album: "Homework".to_string(),
        track_number: 7,
        disc_number: 1,
        duration_secs: 429,
        release_year: Some(1997),
        genres: vec![Genre::Electronic],
        cover_path: None,
        bitrate_kbps: Some(320),
        sample_rate_hz: Some(44100),
        channels: AudioChannels::Stereo,
    };
    catalog.insert_track(track);

    let daft_tracks = catalog.tracks_by_artist("Daft Punk");
    assert_eq!(daft_tracks.len(), 1);
    assert_eq!(daft_tracks[0].title, "Around the World");

    // Book publication insertion
    let book = Book {
        id: "bk_01".to_string(),
        file_id: "f_bk".to_string(),
        title: "Neuromancer".to_string(),
        authors: vec!["William Gibson".to_string()],
        publisher: Some("Ace".to_string()),
        published_year: Some(1984),
        page_count: Some(271),
        cover_path: None,
        isbn: Some("978-0441569595".to_string()),
        format: BookFormat::Epub,
        genres: vec![Genre::SciFi],
    };
    catalog.insert_book(book);

    assert_eq!(catalog.total_item_count(), 3);
}
