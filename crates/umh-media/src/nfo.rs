//! Kodi, Jellyfin, and Emby NFO metadata parser and scraper (`FR-MED-003`).
//!
//! Provides parsing for `<movie>`, `<tvshow>`, and `<episodedetails>` XML NFO documents,
//! URL-only NFO files, and lenient entity decoding without panics.

#![forbid(unsafe_code)]

use crate::error::{MediaError, Result};
use crate::models::CastMember;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Parsed metadata from a `<movie>` NFO document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NfoMovie {
    /// Movie title.
    pub title: Option<String>,
    /// Original foreign/production title.
    pub original_title: Option<String>,
    /// Sort title with leading articles stripped.
    pub sort_title: Option<String>,
    /// Production release year.
    pub year: Option<i32>,
    /// Premiere date string (YYYY-MM-DD).
    pub premiered: Option<String>,
    /// Plot summary / synopsis.
    pub plot: Option<String>,
    /// Marketing tagline.
    pub tagline: Option<String>,
    /// Runtime in minutes.
    pub runtime_minutes: Option<u32>,
    /// MPAA / certification rating string (e.g. "PG-13", "R", "TV-MA").
    pub content_rating: Option<String>,
    /// Extracted genres.
    pub genres: Vec<String>,
    /// Directorial credits.
    pub directors: Vec<String>,
    /// Writing credits.
    pub writers: Vec<String>,
    /// Studio or production company.
    pub studio: Option<String>,
    /// Community rating (0.0 to 10.0 scale).
    pub community_rating: Option<f32>,
    /// Credited cast members.
    pub actors: Vec<CastMember>,
    /// Unique provider IDs (e.g. "imdb" => "tt0133093", "tmdb" => "603").
    pub unique_ids: HashMap<String, String>,
    /// Relative or absolute poster artwork path.
    pub poster_path: Option<String>,
    /// Relative or absolute backdrop artwork path.
    pub backdrop_path: Option<String>,
}

/// Parsed metadata from a `<tvshow>` NFO document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NfoSeries {
    /// Series title.
    pub title: Option<String>,
    /// Original title.
    pub original_title: Option<String>,
    /// Sort title.
    pub sort_title: Option<String>,
    /// First broadcast year.
    pub year: Option<i32>,
    /// Premiere date string (YYYY-MM-DD).
    pub premiered: Option<String>,
    /// Series overview / plot.
    pub plot: Option<String>,
    /// Airing status (e.g. "Continuing", "Ended").
    pub status: Option<String>,
    /// Content rating ceiling.
    pub content_rating: Option<String>,
    /// Extracted genres.
    pub genres: Vec<String>,
    /// Network or broadcast platform (e.g. "HBO", "Netflix", "AMC").
    pub network: Option<String>,
    /// Community rating (0.0 to 10.0).
    pub community_rating: Option<f32>,
    /// Credited actors.
    pub actors: Vec<CastMember>,
    /// Unique provider IDs (e.g. "tvdb" => "81189", "imdb" => "tt0903747").
    pub unique_ids: HashMap<String, String>,
    /// Poster artwork path.
    pub poster_path: Option<String>,
    /// Backdrop artwork path.
    pub backdrop_path: Option<String>,
}

/// Parsed metadata from an `<episodedetails>` NFO document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NfoEpisode {
    /// Episode title.
    pub title: Option<String>,
    /// Parent show title.
    pub show_title: Option<String>,
    /// Season number.
    pub season_number: Option<u32>,
    /// Episode index within season.
    pub episode_number: Option<u32>,
    /// Broadcast air date string (YYYY-MM-DD).
    pub aired: Option<String>,
    /// Episode plot summary.
    pub plot: Option<String>,
    /// Runtime in minutes.
    pub runtime_minutes: Option<u32>,
    /// Community rating (0.0 to 10.0).
    pub community_rating: Option<f32>,
    /// Directors.
    pub directors: Vec<String>,
    /// Writers.
    pub writers: Vec<String>,
    /// Guest and recurring cast members.
    pub actors: Vec<CastMember>,
    /// Unique provider IDs (e.g. "tvdb" => "349232", "imdb" => "tt0959621").
    pub unique_ids: HashMap<String, String>,
}

/// Unified representation of a parsed NFO document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NfoDocument {
    /// Feature film NFO document (`<movie>`).
    Movie(NfoMovie),
    /// TV series NFO document (`<tvshow>`).
    Series(NfoSeries),
    /// Episodic TV episode NFO document (`<episodedetails>`).
    Episode(NfoEpisode),
    /// Plain text URL-only NFO document (e.g. IMDb or TMDb web link).
    UrlOnly {
        /// Raw URL contained in file.
        url: String,
        /// Provider IDs extracted from URL regex.
        unique_ids: HashMap<String, String>,
    },
}

impl NfoDocument {
    /// Returns reference to movie metadata if document represents a movie.
    pub fn as_movie(&self) -> Option<&NfoMovie> {
        match self {
            Self::Movie(m) => Some(m),
            _ => None,
        }
    }

    /// Returns reference to series metadata if document represents a series.
    pub fn as_series(&self) -> Option<&NfoSeries> {
        match self {
            Self::Series(s) => Some(s),
            _ => None,
        }
    }

    /// Returns reference to episode metadata if document represents an episode.
    pub fn as_episode(&self) -> Option<&NfoEpisode> {
        match self {
            Self::Episode(e) => Some(e),
            _ => None,
        }
    }

    /// Returns reference to provider unique IDs map.
    pub fn unique_ids(&self) -> &HashMap<String, String> {
        match self {
            Self::Movie(m) => &m.unique_ids,
            Self::Series(s) => &s.unique_ids,
            Self::Episode(e) => &e.unique_ids,
            Self::UrlOnly { unique_ids, .. } => unique_ids,
        }
    }
}

// ---------------------------------------------------------------------------
// Pure Rust Lenient XML Tokenizer and Tree Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct XmlElement {
    name: String,
    attributes: HashMap<String, String>,
    text: String,
    children: Vec<XmlElement>,
}

impl XmlElement {
    fn new(name: String, attributes: HashMap<String, String>) -> Self {
        Self {
            name,
            attributes,
            text: String::new(),
            children: Vec::new(),
        }
    }

    fn first_child_by_name(&self, name: &str) -> Option<&XmlElement> {
        self.children
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name))
    }

    fn children_by_name(&self, name: &str) -> Vec<&XmlElement> {
        self.children
            .iter()
            .filter(|c| c.name.eq_ignore_ascii_case(name))
            .collect()
    }

    fn text_of_first_child(&self, name: &str) -> Option<String> {
        self.first_child_by_name(name)
            .map(|c| c.text.trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

/// Decodes standard XML entities and numeric character references.
/// Lenient: unescaped ampersands or invalid entities are preserved verbatim.
fn unescape_xml_entities(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '&' {
            let mut entity_name = String::new();
            let mut found_semicolon = false;

            while let Some(&next_ch) = chars.peek() {
                if next_ch == ';' {
                    chars.next(); // consume ';'
                    found_semicolon = true;
                    break;
                } else if next_ch.is_alphanumeric() || next_ch == '#' {
                    entity_name.push(next_ch);
                    chars.next();
                    if entity_name.len() > 10 {
                        break;
                    }
                } else {
                    break;
                }
            }

            if found_semicolon {
                match entity_name.as_str() {
                    "amp" => result.push('&'),
                    "lt" => result.push('<'),
                    "gt" => result.push('>'),
                    "quot" => result.push('"'),
                    "apos" => result.push('\''),
                    _ if entity_name.starts_with("#x") || entity_name.starts_with("#X") => {
                        if let Ok(val) = u32::from_str_radix(&entity_name[2..], 16) {
                            if let Some(c) = char::from_u32(val) {
                                result.push(c);
                            } else {
                                result.push('&');
                                result.push_str(&entity_name);
                                result.push(';');
                            }
                        } else {
                            result.push('&');
                            result.push_str(&entity_name);
                            result.push(';');
                        }
                    }
                    _ if entity_name.starts_with('#') => {
                        if let Ok(val) = entity_name[1..].parse::<u32>() {
                            if let Some(c) = char::from_u32(val) {
                                result.push(c);
                            } else {
                                result.push('&');
                                result.push_str(&entity_name);
                                result.push(';');
                            }
                        } else {
                            result.push('&');
                            result.push_str(&entity_name);
                            result.push(';');
                        }
                    }
                    _ => {
                        result.push('&');
                        result.push_str(&entity_name);
                        result.push(';');
                    }
                }
            } else {
                result.push('&');
                result.push_str(&entity_name);
            }
        } else {
            result.push(ch);
        }
    }

    result
}

/// Parses XML attribute key-value pairs (e.g. `type="imdb" default="true"`).
fn parse_attributes(raw: &str) -> HashMap<String, String> {
    let mut attrs = HashMap::new();
    let bytes = raw.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Skip whitespace
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        // Read attribute name
        let name_start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric()
                || bytes[i] == b'-'
                || bytes[i] == b'_'
                || bytes[i] == b':')
        {
            i += 1;
        }
        let name = match std::str::from_utf8(&bytes[name_start..i]) {
            Ok(s) => s.to_ascii_lowercase(),
            Err(_) => break,
        };

        // Skip whitespace around '='
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
        } else {
            continue;
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        // Read quoted value
        if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
            let quote = bytes[i];
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            if let Ok(val) = std::str::from_utf8(&bytes[val_start..i]) {
                attrs.insert(name, unescape_xml_entities(val));
            }
            if i < bytes.len() && bytes[i] == quote {
                i += 1;
            }
        }
    }

    attrs
}

/// Lenient XML tree parser that ignores comments, processing instructions, and handles unescaped characters.
fn parse_xml_tree(raw_input: &str) -> Option<XmlElement> {
    let clean = raw_input.trim_start_matches('\u{FEFF}').trim();
    if clean.is_empty() {
        return None;
    }

    let mut stack: Vec<XmlElement> = Vec::new();
    let mut root: Option<XmlElement> = None;
    let mut pos = 0;
    let bytes = clean.as_bytes();

    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            // Check for comments <!-- ... -->
            if clean[pos..].starts_with("<!--") {
                if let Some(end) = clean[pos..].find("-->") {
                    pos += end + 3;
                } else {
                    break;
                }
                continue;
            }

            // Check for processing instructions <? ... ?> or <!DOCTYPE ... >
            if clean[pos..].starts_with("<?") {
                if let Some(end) = clean[pos..].find("?>") {
                    pos += end + 2;
                } else {
                    break;
                }
                continue;
            }
            if clean[pos..].starts_with("<!DOCTYPE") || clean[pos..].starts_with("<!doctype") {
                if let Some(end) = clean[pos..].find('>') {
                    pos += end + 1;
                } else {
                    break;
                }
                continue;
            }

            // Check for CDATA <![CDATA[ ... ]]>
            if clean[pos..].starts_with("<![CDATA[") {
                let content_start = pos + 9;
                if let Some(end) = clean[content_start..].find("]]>") {
                    let cdata_text = &clean[content_start..content_start + end];
                    if let Some(top) = stack.last_mut() {
                        top.text.push_str(cdata_text);
                    }
                    pos = content_start + end + 3;
                } else {
                    break;
                }
                continue;
            }

            // Check for closing tag </name>
            if clean[pos..].starts_with("</") {
                let close_start = pos + 2;
                if let Some(end) = clean[close_start..].find('>') {
                    let tag_name = clean[close_start..close_start + end].trim();
                    // Pop matching tag from stack
                    let mut found_index = None;
                    for (idx, elem) in stack.iter().enumerate().rev() {
                        if elem.name.eq_ignore_ascii_case(tag_name) {
                            found_index = Some(idx);
                            break;
                        }
                    }

                    if let Some(idx) = found_index {
                        while stack.len() > idx {
                            let Some(popped) = stack.pop() else {
                                break;
                            };
                            if let Some(parent) = stack.last_mut() {
                                parent.children.push(popped);
                            } else {
                                root = Some(popped);
                            }
                        }
                    }

                    pos = close_start + end + 1;
                } else {
                    break;
                }
                continue;
            }

            // Opening tag or self-closing tag
            let tag_start = pos + 1;
            if let Some(end) = clean[tag_start..].find('>') {
                let tag_content = clean[tag_start..tag_start + end].trim();
                let is_self_closing = tag_content.ends_with('/');
                let clean_content = if is_self_closing {
                    tag_content[..tag_content.len() - 1].trim()
                } else {
                    tag_content
                };

                let mut parts = clean_content.splitn(2, |c: char| c.is_ascii_whitespace());
                let tag_name = parts.next().unwrap_or("").trim().to_ascii_lowercase();
                let raw_attrs = parts.next().unwrap_or("");
                let attributes = parse_attributes(raw_attrs);

                let elem = XmlElement::new(tag_name, attributes);

                if is_self_closing {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(elem);
                    } else {
                        root = Some(elem);
                    }
                } else {
                    stack.push(elem);
                }

                pos = tag_start + end + 1;
            } else {
                break;
            }
        } else {
            // Text node
            let text_start = pos;
            while pos < bytes.len() && bytes[pos] != b'<' {
                pos += 1;
            }
            let raw_text = &clean[text_start..pos];
            let unescaped = unescape_xml_entities(raw_text);

            if let Some(top) = stack.last_mut() {
                top.text.push_str(&unescaped);
            }
        }
    }

    // Flush any remaining elements in stack
    while let Some(elem) = stack.pop() {
        if let Some(parent) = stack.last_mut() {
            parent.children.push(elem);
        } else {
            root = Some(elem);
        }
    }

    root
}

// ---------------------------------------------------------------------------
// NFO Domain Parsers
// ---------------------------------------------------------------------------

fn parse_cast_members(element: &XmlElement) -> Vec<CastMember> {
    let mut actors = Vec::new();
    for (i, actor_elem) in element.children_by_name("actor").iter().enumerate() {
        if let Some(name) = actor_elem.text_of_first_child("name") {
            let character = actor_elem.text_of_first_child("role").unwrap_or_default();
            let order = actor_elem
                .text_of_first_child("order")
                .and_then(|o| o.parse::<u32>().ok())
                .unwrap_or(i as u32);
            let photo_path = actor_elem.text_of_first_child("thumb");

            actors.push(CastMember {
                name,
                character,
                order,
                photo_path,
            });
        }
    }
    actors
}

fn parse_unique_ids(element: &XmlElement) -> HashMap<String, String> {
    let mut ids = HashMap::new();

    // Standard <uniqueid type="imdb" default="true">tt0133093</uniqueid>
    for uid in element.children_by_name("uniqueid") {
        let text = uid.text.trim();
        if !text.is_empty() {
            let provider = uid
                .attributes
                .get("type")
                .cloned()
                .unwrap_or_else(|| "unknown".to_string())
                .to_ascii_lowercase();
            ids.insert(provider, text.to_string());
        }
    }

    // Legacy <id>tt0133093</id>
    if let Some(id) = element.text_of_first_child("id") {
        if id.starts_with("tt") && !ids.contains_key("imdb") {
            ids.insert("imdb".to_string(), id);
        } else if !ids.contains_key("default") {
            ids.insert("default".to_string(), id);
        }
    }

    ids
}

fn parse_community_rating(element: &XmlElement) -> Option<f32> {
    // 1. Check nested <ratings><rating default="true"><value>8.7</value></rating></ratings>
    if let Some(ratings) = element.first_child_by_name("ratings") {
        for rating in ratings.children_by_name("rating") {
            if let Some(val_str) = rating.text_of_first_child("value") {
                if let Ok(val) = val_str.parse::<f32>() {
                    return Some(val);
                }
            }
        }
    }

    // 2. Check direct <rating>8.7</rating>
    if let Some(r_str) = element.text_of_first_child("rating") {
        if let Ok(val) = r_str.parse::<f32>() {
            return Some(val);
        }
    }

    None
}

fn parse_genres(element: &XmlElement) -> Vec<String> {
    let mut genres = Vec::new();
    for g in element.children_by_name("genre") {
        let text = g.text.trim();
        if text.is_empty() {
            continue;
        }
        // Handle slash or comma separated genres e.g. "Action / Sci-Fi"
        if text.contains('/') || text.contains(',') {
            for part in text.split(&['/', ','][..]) {
                let trimmed = part.trim();
                if !trimmed.is_empty()
                    && !genres
                        .iter()
                        .any(|existing: &String| existing.eq_ignore_ascii_case(trimmed))
                {
                    genres.push(trimmed.to_string());
                }
            }
        } else if !genres
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(text))
        {
            genres.push(text.to_string());
        }
    }
    genres
}

fn parse_movie_xml(root: &XmlElement) -> NfoMovie {
    let title = root.text_of_first_child("title");
    let original_title = root.text_of_first_child("originaltitle");
    let sort_title = root.text_of_first_child("sorttitle");
    let year = root
        .text_of_first_child("year")
        .and_then(|y| y.parse::<i32>().ok());
    let premiered = root
        .text_of_first_child("premiered")
        .or_else(|| root.text_of_first_child("releasedate"));
    let plot = root
        .text_of_first_child("plot")
        .or_else(|| root.text_of_first_child("outline"));
    let tagline = root.text_of_first_child("tagline");
    let runtime_minutes = root
        .text_of_first_child("runtime")
        .and_then(|r| r.parse::<u32>().ok());
    let content_rating = root
        .text_of_first_child("mpaa")
        .or_else(|| root.text_of_first_child("certification"));
    let genres = parse_genres(root);
    let directors = root
        .children_by_name("director")
        .into_iter()
        .map(|d| d.text.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let writers = root
        .children_by_name("credits")
        .into_iter()
        .chain(root.children_by_name("writer"))
        .map(|w| w.text.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let studio = root.text_of_first_child("studio");
    let community_rating = parse_community_rating(root);
    let actors = parse_cast_members(root);
    let unique_ids = parse_unique_ids(root);

    // Extract artwork links if present
    let poster_path = root
        .first_child_by_name("art")
        .and_then(|art| art.text_of_first_child("poster"))
        .or_else(|| {
            root.children_by_name("thumb")
                .iter()
                .find(|t| t.attributes.get("aspect").map(|s| s.as_str()) == Some("poster"))
                .map(|t| t.text.trim().to_string())
        });
    let backdrop_path = root
        .first_child_by_name("art")
        .and_then(|art| art.text_of_first_child("fanart"))
        .or_else(|| {
            root.first_child_by_name("fanart")
                .and_then(|f| f.text_of_first_child("thumb"))
        });

    NfoMovie {
        title,
        original_title,
        sort_title,
        year,
        premiered,
        plot,
        tagline,
        runtime_minutes,
        content_rating,
        genres,
        directors,
        writers,
        studio,
        community_rating,
        actors,
        unique_ids,
        poster_path,
        backdrop_path,
    }
}

fn parse_series_xml(root: &XmlElement) -> NfoSeries {
    let title = root.text_of_first_child("title");
    let original_title = root.text_of_first_child("originaltitle");
    let sort_title = root.text_of_first_child("sorttitle");
    let premiered = root.text_of_first_child("premiered");
    let year = root
        .text_of_first_child("year")
        .and_then(|y| y.parse::<i32>().ok())
        .or_else(|| {
            premiered.as_ref().and_then(|p| {
                p.split('-')
                    .next()
                    .and_then(|y_str| y_str.parse::<i32>().ok())
            })
        });
    let plot = root.text_of_first_child("plot");
    let status = root.text_of_first_child("status");
    let content_rating = root
        .text_of_first_child("mpaa")
        .or_else(|| root.text_of_first_child("certification"));
    let genres = parse_genres(root);
    let network = root
        .text_of_first_child("studio")
        .or_else(|| root.text_of_first_child("network"));
    let community_rating = parse_community_rating(root);
    let actors = parse_cast_members(root);
    let unique_ids = parse_unique_ids(root);

    let poster_path = root
        .first_child_by_name("art")
        .and_then(|art| art.text_of_first_child("poster"));
    let backdrop_path = root
        .first_child_by_name("art")
        .and_then(|art| art.text_of_first_child("fanart"))
        .or_else(|| {
            root.first_child_by_name("fanart")
                .and_then(|f| f.text_of_first_child("thumb"))
        });

    NfoSeries {
        title,
        original_title,
        sort_title,
        year,
        premiered,
        plot,
        status,
        content_rating,
        genres,
        network,
        community_rating,
        actors,
        unique_ids,
        poster_path,
        backdrop_path,
    }
}

fn parse_episode_xml(root: &XmlElement) -> NfoEpisode {
    let title = root.text_of_first_child("title");
    let show_title = root.text_of_first_child("showtitle");
    let season_number = root
        .text_of_first_child("season")
        .and_then(|s| s.parse::<u32>().ok());
    let episode_number = root
        .text_of_first_child("episode")
        .and_then(|e| e.parse::<u32>().ok());
    let aired = root
        .text_of_first_child("aired")
        .or_else(|| root.text_of_first_child("premiered"));
    let plot = root.text_of_first_child("plot");
    let runtime_minutes = root
        .text_of_first_child("runtime")
        .and_then(|r| r.parse::<u32>().ok());
    let community_rating = parse_community_rating(root);
    let directors = root
        .children_by_name("director")
        .into_iter()
        .map(|d| d.text.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let writers = root
        .children_by_name("credits")
        .into_iter()
        .chain(root.children_by_name("writer"))
        .map(|w| w.text.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let actors = parse_cast_members(root);
    let unique_ids = parse_unique_ids(root);

    NfoEpisode {
        title,
        show_title,
        season_number,
        episode_number,
        aired,
        plot,
        runtime_minutes,
        community_rating,
        directors,
        writers,
        actors,
        unique_ids,
    }
}

// ---------------------------------------------------------------------------
// Plain Text URL Fallback Parser
// ---------------------------------------------------------------------------

fn extract_url_and_ids(content: &str) -> Option<(String, HashMap<String, String>)> {
    let mut ids = HashMap::new();
    let mut primary_url: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            if primary_url.is_none() {
                primary_url = Some(trimmed.to_string());
            }

            // IMDb URL: https://www.imdb.com/title/tt0133093/
            if let Some(pos) = trimmed.find("imdb.com/title/") {
                let rest = &trimmed[pos + 15..];
                let id_end = rest
                    .find(|c: char| !c.is_ascii_alphanumeric())
                    .unwrap_or(rest.len());
                let imdb_id = &rest[..id_end];
                if imdb_id.starts_with("tt") {
                    ids.insert("imdb".to_string(), imdb_id.to_string());
                }
            }

            // TMDb Movie: https://www.themoviedb.org/movie/603-the-matrix
            if let Some(pos) = trimmed.find("themoviedb.org/movie/") {
                let rest = &trimmed[pos + 21..];
                let id_end = rest
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(rest.len());
                let tmdb_id = &rest[..id_end];
                if !tmdb_id.is_empty() {
                    ids.insert("tmdb".to_string(), tmdb_id.to_string());
                }
            }

            // TMDb TV: https://www.themoviedb.org/tv/1396-breaking-bad
            if let Some(pos) = trimmed.find("themoviedb.org/tv/") {
                let rest = &trimmed[pos + 18..];
                let id_end = rest
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(rest.len());
                let tmdb_id = &rest[..id_end];
                if !tmdb_id.is_empty() {
                    ids.insert("tmdb".to_string(), tmdb_id.to_string());
                }
            }

            // TVDb Series: https://thetvdb.com/series/breaking-bad or id
            if let Some(pos) = trimmed.find("thetvdb.com/") {
                let rest = &trimmed[pos + 13..];
                if let Some(id_pos) = rest.find("id=") {
                    let num_part = &rest[id_pos + 3..];
                    let id_end = num_part
                        .find(|c: char| !c.is_ascii_digit())
                        .unwrap_or(num_part.len());
                    let tvdb_id = &num_part[..id_end];
                    if !tvdb_id.is_empty() {
                        ids.insert("tvdb".to_string(), tvdb_id.to_string());
                    }
                }
            }
        }
    }

    primary_url.map(|url| (url, ids))
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Parses an NFO file content into a typed `NfoDocument`.
///
/// Supports `<movie>`, `<tvshow>`, and `<episodedetails>` root XML elements.
/// If XML parsing fails or document is non-XML, falls back to URL extraction.
pub fn parse_nfo(content: &str) -> Result<NfoDocument> {
    let clean = content.trim_start_matches('\u{FEFF}').trim();
    if clean.is_empty() {
        return Err(MediaError::MalformedNfo("Empty NFO content".to_string()));
    }

    // Try parsing as XML
    if let Some(root) = parse_xml_tree(clean) {
        match root.name.as_str() {
            "movie" => return Ok(NfoDocument::Movie(parse_movie_xml(&root))),
            "tvshow" => return Ok(NfoDocument::Series(parse_series_xml(&root))),
            "episodedetails" => return Ok(NfoDocument::Episode(parse_episode_xml(&root))),
            _ => {
                // If unrecognized root tag, check if any child is recognized
                if let Some(movie) = root.first_child_by_name("movie") {
                    return Ok(NfoDocument::Movie(parse_movie_xml(movie)));
                }
                if let Some(tvshow) = root.first_child_by_name("tvshow") {
                    return Ok(NfoDocument::Series(parse_series_xml(tvshow)));
                }
                if let Some(episode) = root.first_child_by_name("episodedetails") {
                    return Ok(NfoDocument::Episode(parse_episode_xml(episode)));
                }
            }
        }
    }

    // Fallback: URL NFO parsing
    if let Some((url, unique_ids)) = extract_url_and_ids(clean) {
        return Ok(NfoDocument::UrlOnly { url, unique_ids });
    }

    Err(MediaError::MalformedNfo(
        "NFO content contains neither recognized XML root (<movie>, <tvshow>, <episodedetails>) nor valid metadata URL"
            .to_string(),
    ))
}
