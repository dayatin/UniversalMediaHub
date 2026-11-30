//! Comprehensive integration tests for NFO parsing, sidecar asset scraping,
//! and 4-layer metadata precedence resolution (`FR-MED-003`, `FR-MED-006`).

#![forbid(unsafe_code)]

use std::collections::HashMap;
use umh_media::{
    normalize_language_code, parse_nfo, parse_subtitle_filename, resolve_episode_metadata,
    resolve_movie_metadata, resolve_series_metadata, resolve_track_metadata,
    scan_sidecars_from_entries, AudioChannels, AudioCodec, AudioStreamInfo, ContainerFormat,
    ContentRating, Genre, HdrFormat, MediaError, MediaProbeResult, NfoDocument, NfoMovie,
    NfoSeries, ResolutionLabel, SeriesStatus, SubtitleCodec, VideoStreamInfo,
};

// ---------------------------------------------------------------------------
// 1. NFO Parsing Tests
// ---------------------------------------------------------------------------

#[test]
fn test_nfo_movie_parsing_kodi_standard() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
    <movie>
        <title>Inception</title>
        <originaltitle>Inception</originaltitle>
        <sorttitle>Inception, The</sorttitle>
        <year>2010</year>
        <premiered>2010-07-16</premiered>
        <rating>8.8</rating>
        <plot>A thief who steals corporate secrets through the use of dream-sharing technology.</plot>
        <tagline>Your mind is the scene of the crime.</tagline>
        <runtime>148</runtime>
        <mpaa>PG-13</mpaa>
        <genre>Action</genre>
        <genre>Sci-Fi / Adventure</genre>
        <studio>Syncopy</studio>
        <director>Christopher Nolan</director>
        <credits>Christopher Nolan</credits>
        <actor>
            <name>Leonardo DiCaprio</name>
            <role>Dom Cobb</role>
            <order>0</order>
            <thumb>https://example.com/dicaprio.jpg</thumb>
        </actor>
        <actor>
            <name>Joseph Gordon-Levitt</name>
            <role>Arthur</role>
            <order>1</order>
        </actor>
        <uniqueid type="imdb" default="true">tt1375666</uniqueid>
        <uniqueid type="tmdb">27205</uniqueid>
    </movie>"#;

    let doc = parse_nfo(xml).expect("Failed to parse Kodi movie NFO");
    let movie = doc.as_movie().expect("Expected Movie variant");

    assert_eq!(movie.title.as_deref(), Some("Inception"));
    assert_eq!(movie.original_title.as_deref(), Some("Inception"));
    assert_eq!(movie.sort_title.as_deref(), Some("Inception, The"));
    assert_eq!(movie.year, Some(2010));
    assert_eq!(movie.premiered.as_deref(), Some("2010-07-16"));
    assert_eq!(movie.runtime_minutes, Some(148));
    assert_eq!(movie.content_rating.as_deref(), Some("PG-13"));
    assert_eq!(movie.community_rating, Some(8.8));
    assert_eq!(movie.studio.as_deref(), Some("Syncopy"));
    assert_eq!(movie.directors, vec!["Christopher Nolan"]);
    assert_eq!(movie.writers, vec!["Christopher Nolan"]);
    assert_eq!(movie.genres, vec!["Action", "Sci-Fi", "Adventure"]);

    assert_eq!(movie.actors.len(), 2);
    assert_eq!(movie.actors[0].name, "Leonardo DiCaprio");
    assert_eq!(movie.actors[0].character, "Dom Cobb");
    assert_eq!(movie.actors[0].order, 0);
    assert_eq!(
        movie.actors[0].photo_path.as_deref(),
        Some("https://example.com/dicaprio.jpg")
    );

    assert_eq!(
        movie.unique_ids.get("imdb").map(|s| s.as_str()),
        Some("tt1375666")
    );
    assert_eq!(
        movie.unique_ids.get("tmdb").map(|s| s.as_str()),
        Some("27205")
    );
}

#[test]
fn test_nfo_series_parsing_tvshow() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
    <tvshow>
        <title>Breaking Bad</title>
        <year>2008</year>
        <premiered>2008-01-20</premiered>
        <plot>A high school chemistry teacher diagnosed with lung cancer turns to manufacturing methamphetamine.</plot>
        <status>Ended</status>
        <mpaa>TV-MA</mpaa>
        <genre>Crime</genre>
        <genre>Drama</genre>
        <network>AMC</network>
        <actor>
            <name>Bryan Cranston</name>
            <role>Walter White</role>
            <order>0</order>
        </actor>
        <uniqueid type="tvdb">81189</uniqueid>
        <uniqueid type="imdb">tt0903747</uniqueid>
    </tvshow>"#;

    let doc = parse_nfo(xml).expect("Failed to parse series NFO");
    let series = doc.as_series().expect("Expected Series variant");

    assert_eq!(series.title.as_deref(), Some("Breaking Bad"));
    assert_eq!(series.year, Some(2008));
    assert_eq!(series.status.as_deref(), Some("Ended"));
    assert_eq!(series.content_rating.as_deref(), Some("TV-MA"));
    assert_eq!(series.network.as_deref(), Some("AMC"));
    assert_eq!(series.genres, vec!["Crime", "Drama"]);
    assert_eq!(series.actors.len(), 1);
    assert_eq!(series.actors[0].name, "Bryan Cranston");
    assert_eq!(
        series.unique_ids.get("tvdb").map(|s| s.as_str()),
        Some("81189")
    );
    assert_eq!(
        series.unique_ids.get("imdb").map(|s| s.as_str()),
        Some("tt0903747")
    );
}

#[test]
fn test_nfo_episode_parsing_episodedetails() {
    let xml = r#"<episodedetails>
        <title>Ozymandias</title>
        <showtitle>Breaking Bad</showtitle>
        <season>5</season>
        <episode>14</episode>
        <aired>2013-09-15</aired>
        <plot>Everyone copes with the cataclysmic fallout of the shootout in the desert.</plot>
        <runtime>48</runtime>
        <rating>10.0</rating>
        <director>Rian Johnson</director>
        <writer>Moira Walley-Beckett</writer>
        <uniqueid type="tvdb">4630441</uniqueid>
    </episodedetails>"#;

    let doc = parse_nfo(xml).expect("Failed to parse episode NFO");
    let ep = doc.as_episode().expect("Expected Episode variant");

    assert_eq!(ep.title.as_deref(), Some("Ozymandias"));
    assert_eq!(ep.show_title.as_deref(), Some("Breaking Bad"));
    assert_eq!(ep.season_number, Some(5));
    assert_eq!(ep.episode_number, Some(14));
    assert_eq!(ep.aired.as_deref(), Some("2013-09-15"));
    assert_eq!(ep.runtime_minutes, Some(48));
    assert_eq!(ep.community_rating, Some(10.0));
    assert_eq!(ep.directors, vec!["Rian Johnson"]);
    assert_eq!(ep.writers, vec!["Moira Walley-Beckett"]);
    assert_eq!(
        ep.unique_ids.get("tvdb").map(|s| s.as_str()),
        Some("4630441")
    );
}

#[test]
fn test_nfo_url_only_fallback() {
    let plain_url =
        "https://www.imdb.com/title/tt0133093/\nhttps://www.themoviedb.org/movie/603-the-matrix";
    let doc = parse_nfo(plain_url).expect("Failed to parse URL NFO");

    match doc {
        NfoDocument::UrlOnly { url, unique_ids } => {
            assert!(url.contains("imdb.com"));
            assert_eq!(
                unique_ids.get("imdb").map(|s| s.as_str()),
                Some("tt0133093")
            );
            assert_eq!(unique_ids.get("tmdb").map(|s| s.as_str()), Some("603"));
        }
        _ => panic!("Expected UrlOnly variant"),
    }
}

#[test]
fn test_nfo_malformed_xml_resilience() {
    // Unescaped '&' in text, comments, CDATA, and unclosed tags
    let messy_xml = r#"
    <!-- Legacy scraper export -->
    <movie>
        <title>Fast & Furious<![CDATA[ 6]]></title>
        <plot>Hobbs has Dom & Brian reassemble their crew in order to take down a mastermind.</plot>
        <year>2013</year>
        <genre>Action & Adventure</genre>
    "#;

    let doc = parse_nfo(messy_xml).expect("Should recover from messy XML");
    let movie = doc.as_movie().expect("Expected Movie variant");

    assert_eq!(movie.title.as_deref(), Some("Fast & Furious 6"));
    assert_eq!(movie.year, Some(2013));
    assert!(movie.plot.as_ref().unwrap().contains("Dom & Brian"));
}

#[test]
fn test_nfo_empty_or_invalid_returns_error() {
    let empty = "   \n\t  ";
    assert!(matches!(parse_nfo(empty), Err(MediaError::MalformedNfo(_))));

    let non_xml_garbage = "Lorem ipsum dolor sit amet, consectetur adipiscing elit.";
    assert!(matches!(
        parse_nfo(non_xml_garbage),
        Err(MediaError::MalformedNfo(_))
    ));
}

// ---------------------------------------------------------------------------
// 2. Sidecar Asset & Subtitle Discovery Tests
// ---------------------------------------------------------------------------

#[test]
fn test_language_code_normalization() {
    assert_eq!(normalize_language_code("en").as_deref(), Some("eng"));
    assert_eq!(normalize_language_code("eng").as_deref(), Some("eng"));
    assert_eq!(normalize_language_code("es").as_deref(), Some("spa"));
    assert_eq!(normalize_language_code("spa").as_deref(), Some("spa"));
    assert_eq!(normalize_language_code("FR").as_deref(), Some("fra"));
    assert_eq!(normalize_language_code("deu").as_deref(), Some("deu"));
    assert_eq!(normalize_language_code("ja").as_deref(), Some("jpn"));
    assert_eq!(normalize_language_code("zh").as_deref(), Some("zho"));
    assert_eq!(normalize_language_code("rus").as_deref(), Some("rus"));
    assert_eq!(normalize_language_code("unknown_xyz"), None);
}

#[test]
fn test_subtitle_filename_parsing() {
    let base = "The.Matrix.1999";

    // 1. Language only .srt
    let sub1 = parse_subtitle_filename(base, "The.Matrix.1999.en.srt").unwrap();
    assert_eq!(sub1.codec, SubtitleCodec::SubRip);
    assert_eq!(sub1.language.as_deref(), Some("eng"));
    assert!(!sub1.is_forced);
    assert!(!sub1.is_sdh);

    // 2. Forced subtitle .srt
    let sub2 = parse_subtitle_filename(base, "The.Matrix.1999.spa.forced.srt").unwrap();
    assert_eq!(sub2.language.as_deref(), Some("spa"));
    assert!(sub2.is_forced);
    assert!(!sub2.is_sdh);

    // 3. SDH WebVTT .vtt
    let sub3 = parse_subtitle_filename(base, "The.Matrix.1999.fr.sdh.vtt").unwrap();
    assert_eq!(sub3.codec, SubtitleCodec::WebVtt);
    assert_eq!(sub3.language.as_deref(), Some("fra"));
    assert!(sub3.is_sdh);

    // 4. Custom title commentary .ass
    let sub4 =
        parse_subtitle_filename(base, "The.Matrix.1999.Director's Commentary.en.ass").unwrap();
    assert_eq!(sub4.codec, SubtitleCodec::Ass);
    assert_eq!(sub4.language.as_deref(), Some("eng"));
    assert_eq!(sub4.title.as_deref(), Some("Director's Commentary"));

    // 5. Standalone language subtitle
    let sub5 = parse_subtitle_filename(base, "eng.forced.srt").unwrap();
    assert_eq!(sub5.language.as_deref(), Some("eng"));
    assert!(sub5.is_forced);

    // 6. Non-subtitle file
    assert!(parse_subtitle_filename(base, "The.Matrix.1999.nfo").is_none());
    assert!(parse_subtitle_filename(base, "The.Matrix.1999.jpg").is_none());
}

#[test]
fn test_sidecar_asset_discovery_from_entries() {
    let media_file = "Inception (2010).mkv";
    let entries = [
        "Inception (2010).mkv",
        "Inception (2010)-poster.jpg",
        "Inception (2010)-fanart.jpg",
        "Inception (2010).nfo",
        "Inception (2010).en.srt",
        "Inception (2010).es.forced.srt",
        "poster.jpg", // generic fallback
        "fanart.jpg", // generic fallback
        "sample.jpg", // extra
    ];

    let sidecars = scan_sidecars_from_entries(media_file, &entries);

    // Direct match must win over generic fallback
    assert_eq!(
        sidecars.poster.as_ref().map(|p| p.path.as_str()),
        Some("Inception (2010)-poster.jpg")
    );
    assert_eq!(
        sidecars.backdrop.as_ref().map(|b| b.path.as_str()),
        Some("Inception (2010)-fanart.jpg")
    );
    assert_eq!(
        sidecars.nfo.as_ref().map(|n| n.path.as_str()),
        Some("Inception (2010).nfo")
    );

    // Subtitles
    assert_eq!(sidecars.subtitles.len(), 2);
    assert!(sidecars
        .subtitles
        .iter()
        .any(|s| s.language.as_deref() == Some("eng") && !s.is_forced));
    assert!(sidecars
        .subtitles
        .iter()
        .any(|s| s.language.as_deref() == Some("spa") && s.is_forced));

    // Extras
    assert_eq!(sidecars.extras.len(), 1);
    assert_eq!(sidecars.extras[0].path, "sample.jpg");
}

#[test]
fn test_sidecar_generic_artwork_fallback() {
    let media_file = "Movie.mkv";
    let entries = ["Movie.mkv", "cover.jpg", "backdrop.png"];

    let sidecars = scan_sidecars_from_entries(media_file, &entries);
    assert_eq!(
        sidecars.poster.as_ref().map(|p| p.path.as_str()),
        Some("cover.jpg")
    );
    assert_eq!(
        sidecars.backdrop.as_ref().map(|b| b.path.as_str()),
        Some("backdrop.png")
    );
}

#[test]
fn test_sidecar_lyrics_discovery() {
    let track_file = "01 - Bohemian Rhapsody.flac";
    let entries = [
        "01 - Bohemian Rhapsody.flac",
        "01 - Bohemian Rhapsody.lrc",
        "folder.jpg",
    ];

    let sidecars = scan_sidecars_from_entries(track_file, &entries);
    assert_eq!(
        sidecars.lyrics.as_ref().map(|l| l.path.as_str()),
        Some("01 - Bohemian Rhapsody.lrc")
    );
    assert_eq!(
        sidecars.poster.as_ref().map(|p| p.path.as_str()),
        Some("folder.jpg")
    );
}

// ---------------------------------------------------------------------------
// 3. 4-Layer Metadata Precedence Tests (FR-MED-003)
// ---------------------------------------------------------------------------

fn create_sample_probe(title: Option<&str>, year: Option<&str>, duration: f64) -> MediaProbeResult {
    let mut tags = HashMap::new();
    if let Some(t) = title {
        tags.insert("title".to_string(), t.to_string());
    }
    if let Some(y) = year {
        tags.insert("date".to_string(), y.to_string());
    }

    MediaProbeResult {
        container: ContainerFormat {
            format_name: "matroska,webm".to_string(),
            format_long_name: Some("Matroska".to_string()),
            duration_secs: duration,
            size_bytes: 4_000_000_000,
            bitrate_kbps: Some(15000),
            tags,
        },
        video_streams: vec![VideoStreamInfo {
            index: 0,
            codec_name: "hevc".to_string(),
            profile: Some("Main 10".to_string()),
            width: 3840,
            height: 2160,
            display_aspect_ratio: Some("16:9".to_string()),
            frame_rate: 23.976,
            pixel_format: Some("yuv420p10le".to_string()),
            color_space: Some("bt2020nc".to_string()),
            color_transfer: Some("smpte2084".to_string()),
            color_primaries: Some("bt2020".to_string()),
            hdr: HdrFormat::Hdr10,
            bit_depth: 10,
            bitrate_kbps: Some(14000),
            duration_secs: Some(duration),
            tags: HashMap::new(),
        }],
        audio_streams: vec![AudioStreamInfo {
            index: 1,
            codec: AudioCodec::TrueHd,
            codec_name: "truehd".to_string(),
            profile: None,
            channels: AudioChannels::Surround71,
            channel_count: 8,
            channel_layout: Some("7.1".to_string()),
            sample_rate_hz: 48000,
            bitrate_kbps: Some(3000),
            language: Some("eng".to_string()),
            title: Some("TrueHD 7.1".to_string()),
            is_default: true,
        }],
        subtitle_streams: vec![],
        chapters: vec![],
    }
}

#[test]
fn test_movie_layer_1_nfo_overrides_all() {
    let file_path = "G:/media/The.Matrix.1999.2160p.UHD.mkv";
    let probe = create_sample_probe(Some("Embedded Matrix Title"), Some("2001"), 8160.0);

    let nfo = NfoMovie {
        title: Some("The Matrix — Wachowski Masterpiece".to_string()),
        year: Some(1999),
        plot: Some(
            "A computer hacker learns from mysterious rebels about the true nature of his reality."
                .to_string(),
        ),
        content_rating: Some("R".to_string()),
        genres: vec!["Sci-Fi".to_string(), "Action".to_string()],
        ..Default::default()
    };

    let entries = [
        "The.Matrix.1999.2160p.UHD.mkv",
        "The.Matrix.1999.2160p.UHD-poster.jpg",
        "The.Matrix.1999.2160p.UHD.en.srt",
    ];
    let sidecars = scan_sidecars_from_entries("The.Matrix.1999.2160p.UHD.mkv", &entries);

    let movie = resolve_movie_metadata(
        "file-matrix-01",
        file_path,
        "host-node-01",
        Some(&probe),
        Some(&nfo),
        Some(&sidecars),
    );

    // Layer 1 NFO overrides Layer 2 Probe Title
    assert_eq!(movie.title, "The Matrix — Wachowski Masterpiece");
    // Sort title correctly generated from NFO title
    assert_eq!(movie.sort_title, "Matrix — Wachowski Masterpiece, The");
    // Year from NFO (1999) overrides Probe (2001)
    assert_eq!(movie.release_year, Some(1999));
    // Plot from NFO
    assert!(movie
        .overview
        .as_ref()
        .unwrap()
        .starts_with("A computer hacker"));
    // Content rating from NFO
    assert_eq!(movie.content_rating, ContentRating::R);
    // Genres from NFO
    assert_eq!(movie.genres, vec![Genre::SciFi, Genre::Action]);

    // Layer 3 Sidecars: Poster & Subtitle integrated into versions
    assert_eq!(
        movie.poster_path.as_deref(),
        Some("The.Matrix.1999.2160p.UHD-poster.jpg")
    );
    assert_eq!(movie.versions.len(), 1);
    let v = &movie.versions[0];
    assert_eq!(v.resolution, ResolutionLabel::Res2160p_4K);
    assert_eq!(v.hdr, HdrFormat::Hdr10);
    // Sidecar subtitle attached with external flag
    assert_eq!(v.subtitle_streams.len(), 1);
    assert!(v.subtitle_streams[0].is_external);
    assert_eq!(v.subtitle_streams[0].language.as_deref(), Some("eng"));
}

#[test]
fn test_movie_layer_2_probe_tags_override_filename_fallback() {
    let file_path = "G:/media/Interstellar.2014.1080p.BluRay.x264.mkv";
    // No NFO, but Probe has container tags
    let mut probe = create_sample_probe(
        Some("Interstellar: Special Edition"),
        Some("2014-11-07"),
        10140.0,
    );
    probe.container.tags.insert(
        "description".to_string(),
        "Explorers travel through a wormhole.".to_string(),
    );
    probe
        .container
        .tags
        .insert("genre".to_string(), "Adventure, Drama, Sci-Fi".to_string());
    probe
        .container
        .tags
        .insert("rating".to_string(), "PG-13".to_string());

    let movie = resolve_movie_metadata(
        "file-interstellar-01",
        file_path,
        "host-node-01",
        Some(&probe),
        None, // No NFO
        None, // No sidecars
    );

    // Title from Probe tags
    assert_eq!(movie.title, "Interstellar: Special Edition");
    assert_eq!(movie.release_year, Some(2014));
    assert_eq!(
        movie.overview.as_deref(),
        Some("Explorers travel through a wormhole.")
    );
    assert_eq!(movie.content_rating, ContentRating::PG13);
    assert_eq!(
        movie.genres,
        vec![Genre::Adventure, Genre::Drama, Genre::SciFi]
    );
}

#[test]
fn test_movie_layer_4_filename_fallback_when_no_nfo_or_probe_tags() {
    let file_path = "G:/media/Gladiator.2000.Extended.Cut.1080p.mkv";
    // Probe has no title tag and no date tag
    let probe = create_sample_probe(None, None, 9300.0);

    let movie = resolve_movie_metadata(
        "file-gladiator-01",
        file_path,
        "host-node-01",
        Some(&probe),
        None,
        None,
    );

    // Filename sanitized fallback
    assert_eq!(movie.title, "Gladiator");
    assert_eq!(movie.sort_title, "Gladiator");
    assert_eq!(movie.release_year, Some(2000));
    assert_eq!(movie.content_rating, ContentRating::NotRated);
    assert!(movie.genres.is_empty());
}

#[test]
fn test_series_and_episode_metadata_resolution() {
    let dir_path = "G:/media/TV/The Wire (2002)";
    let nfo_series = NfoSeries {
        title: Some("The Wire".to_string()),
        year: Some(2002),
        plot: Some("The Baltimore drug scene, as seen through the eyes of drug dealers and law enforcement.".to_string()),
        status: Some("Ended".to_string()),
        content_rating: Some("TV-MA".to_string()),
        genres: vec!["Crime".to_string(), "Drama".to_string(), "Thriller".to_string()],
        network: Some("HBO".to_string()),
        ..Default::default()
    };

    let series = resolve_series_metadata("series-wire", dir_path, Some(&nfo_series), None);
    assert_eq!(series.title, "The Wire");
    assert_eq!(series.sort_title, "Wire, The");
    assert_eq!(series.first_aired_year, Some(2002));
    assert_eq!(series.status, SeriesStatus::Ended);
    assert_eq!(series.content_rating, ContentRating::TVMA);
    assert_eq!(
        series.genres,
        vec![Genre::Crime, Genre::Drama, Genre::Thriller]
    );
    assert_eq!(series.network.as_deref(), Some("HBO"));

    // Episode resolution
    let ep_file = "G:/media/TV/The Wire/Season 1/The.Wire.S01E01.The.Target.mkv";
    let ep_entries = [
        "The.Wire.S01E01.The.Target.mkv",
        "The.Wire.S01E01.The.Target-thumb.jpg",
        "The.Wire.S01E01.The.Target.en.srt",
    ];
    let ep_sidecars = scan_sidecars_from_entries("The.Wire.S01E01.The.Target.mkv", &ep_entries);
    let ep_probe = create_sample_probe(Some("The Target"), Some("2002-06-02"), 3600.0);

    let episode = resolve_episode_metadata(
        "ep-wire-s01e01",
        "series-wire",
        "file-wire-01",
        ep_file,
        "host-node-01",
        Some(&ep_probe),
        None, // No episode NFO, rely on Probe tag & filename S01E01 regex
        Some(&ep_sidecars),
    );

    assert_eq!(episode.season_number, 1);
    assert_eq!(episode.episode_number, 1);
    assert_eq!(episode.title, "The Target");
    assert_eq!(
        episode.thumbnail_path.as_deref(),
        Some("The.Wire.S01E01.The.Target-thumb.jpg")
    );
    assert_eq!(episode.versions.len(), 1);
    assert_eq!(episode.versions[0].subtitle_streams.len(), 1);
    assert!(episode.versions[0].subtitle_streams[0].is_external);
    assert_eq!(
        episode.versions[0].subtitle_streams[0].language.as_deref(),
        Some("eng")
    );
}

#[test]
fn test_music_track_metadata_resolution() {
    let file_path = "G:/music/Pink Floyd - The Dark Side of the Moon/04 - Time.flac";
    let mut probe = create_sample_probe(Some("Time"), Some("1973"), 425.0);
    probe
        .container
        .tags
        .insert("artist".to_string(), "Pink Floyd".to_string());
    probe
        .container
        .tags
        .insert("album".to_string(), "The Dark Side of the Moon".to_string());
    probe
        .container
        .tags
        .insert("track".to_string(), "4/10".to_string());
    probe
        .container
        .tags
        .insert("disc".to_string(), "1".to_string());
    probe
        .container
        .tags
        .insert("genre".to_string(), "Rock / Progressive Rock".to_string());

    let entries = ["04 - Time.flac", "04 - Time.lrc", "cover.jpg"];
    let sidecars = scan_sidecars_from_entries("04 - Time.flac", &entries);

    let track = resolve_track_metadata(
        "track-pink-floyd-time",
        "file-flac-01",
        file_path,
        Some(&probe),
        Some(&sidecars),
    );

    assert_eq!(track.title, "Time");
    assert_eq!(track.artist, "Pink Floyd");
    assert_eq!(track.album, "The Dark Side of the Moon");
    assert_eq!(track.track_number, 4);
    assert_eq!(track.disc_number, 1);
    assert_eq!(track.release_year, Some(1973));
    assert_eq!(track.duration_secs, 425);
    assert_eq!(track.cover_path.as_deref(), Some("cover.jpg"));
    assert_eq!(track.genres, vec![Genre::Rock]);
}
