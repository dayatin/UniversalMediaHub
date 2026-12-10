//! Search Index Repository for SQLite FTS5 Full-Text and Trigram Queries.
//!
//! Provides BM25 ranked full-text searches and trigram substring lookups.
//! Conforms to `ADR-002`, `FR-FIL-002`, and `NFR-PERF-002`.

use tracing::debug;
use umh_core::error::UMHError;

use crate::db::SqliteDb;
use crate::repository::models::SearchResultRecord;

/// Repository for managing and querying SQLite FTS5 search indices.
#[derive(Debug, Clone)]
pub struct SearchIndexRepository {
    db: SqliteDb,
}

impl SearchIndexRepository {
    /// Create a new `SearchIndexRepository` with the given database manager.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Index or update a file in the full-text and trigram virtual tables.
    #[allow(clippy::too_many_arguments)]
    pub async fn index_file(
        &self,
        file_id: &str,
        storage_root_id: &str,
        relative_path: &str,
        filename: &str,
        title: Option<&str>,
        artist: Option<&str>,
        album: Option<&str>,
        genre: Option<&str>,
        content_tags: Option<&str>,
    ) -> Result<(), UMHError> {
        debug!(file_id = %file_id, filename = %filename, "Updating search indices");

        // 1. Delete prior entries if present to prevent duplicate hits
        self.remove_file(file_id).await?;

        // 2. Insert into FTS5 unicode61 search index
        sqlx::query(
            "INSERT INTO file_search_index (\
                file_id, storage_root_id, relative_path, filename, title, artist, album, genre, content_tags\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?);",
        )
        .bind(file_id)
        .bind(storage_root_id)
        .bind(relative_path)
        .bind(filename)
        .bind(title)
        .bind(artist)
        .bind(album)
        .bind(genre)
        .bind(content_tags)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to insert into file_search_index: {e}")))?;

        // 3. Insert into FTS5 trigram substring index
        sqlx::query("INSERT INTO file_trigram_index (file_id, filename, title) VALUES (?, ?, ?);")
            .bind(file_id)
            .bind(filename)
            .bind(title)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to insert into file_trigram_index: {e}"))
            })?;

        Ok(())
    }

    /// Remove a file from both full-text and trigram indices.
    pub async fn remove_file(&self, file_id: &str) -> Result<(), UMHError> {
        sqlx::query(
            "DELETE FROM file_search_index WHERE rowid IN (SELECT rowid FROM file_search_index WHERE file_id = ?);",
        )
        .bind(file_id)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!("Failed to delete from file_search_index: {e}"))
        })?;

        sqlx::query(
            "DELETE FROM file_trigram_index WHERE rowid IN (SELECT rowid FROM file_trigram_index WHERE file_id = ?);",
        )
        .bind(file_id)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| {
            UMHError::Database(format!("Failed to delete from file_trigram_index: {e}"))
        })?;

        Ok(())
    }

    /// Execute a ranked BM25 full-text search query across filenames, titles, artists, and tags.
    ///
    /// Completes in `< 15 ms` across libraries exceeding 100,000 files (`NFR-PERF-002`).
    pub async fn search_bm25(
        &self,
        query_str: &str,
        limit: u32,
    ) -> Result<Vec<SearchResultRecord>, UMHError> {
        let records = sqlx::query_as::<_, SearchResultRecord>(
            "SELECT file_id, storage_root_id, relative_path, filename, title, bm25(file_search_index) AS rank \
             FROM file_search_index \
             WHERE file_search_index MATCH ? \
             ORDER BY rank \
             LIMIT ?;",
        )
        .bind(query_str)
        .bind(limit)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("FTS5 BM25 search failed for '{query_str}': {e}")))?;

        Ok(records)
    }

    /// Execute an instantaneous substring/infix search query via trigram tokenization.
    pub async fn search_trigram(
        &self,
        substring: &str,
        limit: u32,
    ) -> Result<Vec<SearchResultRecord>, UMHError> {
        let records = sqlx::query_as::<_, SearchResultRecord>(
            "SELECT s.file_id, s.storage_root_id, s.relative_path, s.filename, s.title, 0.0 AS rank \
             FROM file_trigram_index t \
             JOIN file_search_index s ON s.file_id = t.file_id \
             WHERE file_trigram_index MATCH ? \
             LIMIT ?;",
        )
        .bind(substring)
        .bind(limit)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Trigram search failed for '{substring}': {e}")))?;

        Ok(records)
    }
}

/// Denormalized media document indexed into `media_fts_index` and `media_search_meta` (`Subphase 3.2.1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFtsDocument {
    /// Catalog item identifier (`movie-...`, `series-...`, `track-...`, `photo-...`).
    pub entity_id: String,
    /// Normalized domain (`Movie`, `Series`, `Track`, `Photo`, `Book`).
    pub domain: String,
    /// Display title.
    pub title: String,
    /// Article-stripped sort title.
    pub sort_title: String,
    /// Plot synopsis / caption / album description.
    pub overview: String,
    /// Cast, directors, artists, or photographers joined by space.
    pub cast_crew: String,
    /// Genres joined by comma/space for facet & FTS matching.
    pub genres: String,
    /// Custom user tags joined by comma/space.
    pub tags: String,
    /// Source filename(s) or relative path hint.
    pub filename: String,
    /// EXIF camera/location or technical metadata text.
    pub exif_meta: String,
    /// Release or air year, if known.
    pub release_year: Option<i32>,
    /// Primary resolution badge (e.g. `4K`, `1080p`, `720p`, `480p`).
    pub resolution: String,
    /// Primary normalized codec (e.g. `hevc`, `h264`, `av1`, `aac`).
    pub codec: String,
    /// Epoch seconds when indexed.
    pub updated_at: i64,
}

/// Unified search filter constraints (`GET /api/v1/search`).
#[derive(Debug, Clone, Default)]
pub struct MediaSearchFilter {
    /// Optional free-text full-text search query.
    pub q: Option<String>,
    /// Optional domain filter (`Movie`, `Series`, `Track`, `Photo`, `Book`).
    pub domain: Option<String>,
    /// Optional genre substring match.
    pub genre: Option<String>,
    /// Optional exact release/air year.
    pub year: Option<i32>,
    /// Optional resolution filter (e.g. `1080p`, `4K`).
    pub resolution: Option<String>,
    /// Optional custom tag filter.
    pub tag: Option<String>,
    /// Optional profile ID scoping custom user tags.
    pub profile_id: Option<String>,
    /// Optional codec filter (`h264`, `hevc`, `av1`, etc.).
    pub codec: Option<String>,
    /// Maximum matched IDs to return.
    pub limit: u32,
}

/// Ranked FTS5 match returned by [`MediaSearchRepository::query_media`].
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct MediaFtsHit {
    /// Catalog entity ID.
    pub entity_id: String,
    /// Entity domain (`Movie`, `Series`, `Track`, `Photo`, `Book`).
    pub domain: String,
    /// SQLite BM25 relevance score (lower is better match; `0.0` for pure facet queries).
    pub rank: f64,
}

/// Persisted custom user tag record (`media_user_tags`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, sqlx::FromRow)]
pub struct PersistedMediaTag {
    /// Viewer profile ID.
    pub profile_id: String,
    /// Target media entity ID.
    pub entity_id: String,
    /// Normalized lowercase tag string.
    pub tag: String,
    /// RFC 3339 creation timestamp.
    pub created_at: String,
}

/// Sanitizes arbitrary user search input into safe FTS5 prefix expressions.
pub fn sanitize_fts5_prefix_query(raw: &str) -> String {
    let tokens: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect();
    tokens.join(" ")
}

/// SQLite FTS5 + faceted metadata repository for cross-domain media search and custom user tags.
#[derive(Debug, Clone)]
pub struct MediaSearchRepository {
    db: SqliteDb,
}

impl MediaSearchRepository {
    /// Constructs a repository backed by `SqliteDb`.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Indexes or replaces a single media document in `media_fts_index` and `media_search_meta`.
    pub async fn upsert_media_document(&self, doc: &MediaFtsDocument) -> Result<(), UMHError> {
        self.upsert_media_documents_batch(std::slice::from_ref(doc))
            .await
    }

    /// Transactionally indexes a batch of media documents (supports 10,000+ item batching).
    pub async fn upsert_media_documents_batch(
        &self,
        docs: &[MediaFtsDocument],
    ) -> Result<(), UMHError> {
        if docs.is_empty() {
            return Ok(());
        }
        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed to start FTS batch tx: {e}")))?;

        for doc in docs {
            let existing_rowid: Option<Option<i64>> =
                sqlx::query_scalar("SELECT fts_rowid FROM media_search_meta WHERE entity_id = ?;")
                    .bind(&doc.entity_id)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|e| {
                        UMHError::Database(format!("Failed checking existing FTS rowid: {e}"))
                    })?;

            if let Some(Some(rid)) = existing_rowid {
                sqlx::query("DELETE FROM media_fts_index WHERE rowid = ?;")
                    .bind(rid)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| {
                        UMHError::Database(format!("Failed deleting old FTS doc by rowid: {e}"))
                    })?;
            }

            let fts_res = sqlx::query(
                "INSERT INTO media_fts_index \
                 (entity_id, domain, title, sort_title, overview, cast_crew, genres, tags, filename, exif_meta) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?);",
            )
            .bind(&doc.entity_id)
            .bind(&doc.domain)
            .bind(&doc.title)
            .bind(&doc.sort_title)
            .bind(&doc.overview)
            .bind(&doc.cast_crew)
            .bind(&doc.genres)
            .bind(&doc.tags)
            .bind(&doc.filename)
            .bind(&doc.exif_meta)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(format!("Failed inserting FTS doc: {e}")))?;

            let fts_rowid = fts_res.last_insert_rowid();

            sqlx::query(
                "INSERT INTO media_search_meta \
                 (entity_id, domain, genre_csv, release_year, resolution, codec, tags_csv, fts_rowid, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
                 ON CONFLICT(entity_id) DO UPDATE SET \
                     domain = excluded.domain, \
                     genre_csv = excluded.genre_csv, \
                     release_year = excluded.release_year, \
                     resolution = excluded.resolution, \
                     codec = excluded.codec, \
                     tags_csv = excluded.tags_csv, \
                     fts_rowid = excluded.fts_rowid, \
                     updated_at = excluded.updated_at;",
            )
            .bind(&doc.entity_id)
            .bind(&doc.domain)
            .bind(doc.genres.to_lowercase())
            .bind(doc.release_year)
            .bind(doc.resolution.to_lowercase())
            .bind(doc.codec.to_lowercase())
            .bind(doc.tags.to_lowercase())
            .bind(fts_rowid)
            .bind(doc.updated_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(format!("Failed upserting search meta: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(format!("Failed committing FTS batch tx: {e}")))?;
        Ok(())
    }

    /// Executes a ranked BM25 full-text search combined with indexed facet filters.
    pub async fn query_media(
        &self,
        filter: &MediaSearchFilter,
    ) -> Result<Vec<MediaFtsHit>, UMHError> {
        let limit = i64::from(filter.limit.clamp(1, 500));
        let domain_norm = filter
            .domain
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"));
        let genre_like = filter
            .genre
            .as_deref()
            .map(|g| format!("%{}%", g.trim().to_lowercase()))
            .filter(|g| g != "%%");
        let res_norm = filter
            .resolution
            .as_deref()
            .map(|r| r.trim().to_lowercase())
            .filter(|r| !r.is_empty());
        let tag_norm = filter
            .tag
            .as_deref()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty());
        let tag_like = tag_norm.as_ref().map(|t| format!("%{t}%"));
        let profile_norm = filter
            .profile_id
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty());
        let codec_norm = filter
            .codec
            .as_deref()
            .map(|c| c.trim().to_lowercase())
            .filter(|c| !c.is_empty());

        let fts_expr = filter
            .q
            .as_deref()
            .map(sanitize_fts5_prefix_query)
            .filter(|s| !s.is_empty());

        let rows = if let Some(expr) = fts_expr {
            sqlx::query_as::<_, MediaFtsHit>(
                "SELECT m.entity_id, m.domain, bm25(media_fts_index, 0.0, 0.0, 5.0, 3.0, 1.0, 2.5, 2.0, 3.0, 1.5, 1.0) AS rank \
                 FROM media_fts_index \
                 JOIN media_search_meta m ON m.fts_rowid = media_fts_index.rowid \
                 WHERE media_fts_index MATCH ?1 \
                   AND (?2 IS NULL OR LOWER(m.domain) = LOWER(?2)) \
                   AND (?3 IS NULL OR m.genre_csv LIKE ?3) \
                   AND (?4 IS NULL OR m.release_year = ?4) \
                   AND (?5 IS NULL OR m.resolution = ?5) \
                   AND (?6 IS NULL OR (?8 IS NULL AND m.tags_csv LIKE ?6) OR EXISTS (SELECT 1 FROM media_user_tags t WHERE t.entity_id = m.entity_id AND t.profile_id = ?8 AND t.tag = ?9)) \
                   AND (?7 IS NULL OR m.codec = ?7) \
                 ORDER BY rank ASC \
                 LIMIT ?10;",
            )
            .bind(expr)
            .bind(domain_norm)
            .bind(genre_like)
            .bind(filter.year)
            .bind(res_norm)
            .bind(tag_like)
            .bind(codec_norm)
            .bind(profile_norm)
            .bind(tag_norm)
            .bind(limit)
            .fetch_all(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(format!("FTS5 media search failed: {e}")))?
        } else {
            sqlx::query_as::<_, MediaFtsHit>(
                "SELECT m.entity_id, m.domain, 0.0 AS rank \
                 FROM media_search_meta m \
                 WHERE (?1 IS NULL OR LOWER(m.domain) = LOWER(?1)) \
                   AND (?2 IS NULL OR m.genre_csv LIKE ?2) \
                   AND (?3 IS NULL OR m.release_year = ?3) \
                   AND (?4 IS NULL OR m.resolution = ?4) \
                   AND (?5 IS NULL OR (?7 IS NULL AND m.tags_csv LIKE ?5) OR EXISTS (SELECT 1 FROM media_user_tags t WHERE t.entity_id = m.entity_id AND t.profile_id = ?7 AND t.tag = ?8)) \
                   AND (?6 IS NULL OR m.codec = ?6) \
                 ORDER BY m.updated_at DESC \
                 LIMIT ?9;",
            )
            .bind(domain_norm)
            .bind(genre_like)
            .bind(filter.year)
            .bind(res_norm)
            .bind(tag_like)
            .bind(codec_norm)
            .bind(profile_norm)
            .bind(tag_norm)
            .bind(limit)
            .fetch_all(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(format!("Faceted media search failed: {e}")))?
        };

        Ok(rows)
    }

    /// Adds a custom user tag to `media_user_tags` and refreshes the entity's FTS5 tags.
    pub async fn add_tag(
        &self,
        profile_id: &str,
        entity_id: &str,
        tag: &str,
        created_at: &str,
    ) -> Result<(), UMHError> {
        let norm_tag = tag.trim().to_lowercase();
        sqlx::query(
            "INSERT OR IGNORE INTO media_user_tags (profile_id, entity_id, tag, created_at) VALUES (?, ?, ?, ?);",
        )
        .bind(profile_id)
        .bind(entity_id)
        .bind(&norm_tag)
        .bind(created_at)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed inserting user tag: {e}")))?;

        self.sync_entity_tags_to_fts(profile_id, entity_id).await
    }

    /// Removes a custom user tag from `media_user_tags` and refreshes FTS5 tags.
    pub async fn remove_tag(
        &self,
        profile_id: &str,
        entity_id: &str,
        tag: &str,
    ) -> Result<(), UMHError> {
        let norm_tag = tag.trim().to_lowercase();
        sqlx::query(
            "DELETE FROM media_user_tags WHERE profile_id = ? AND entity_id = ? AND tag = ?;",
        )
        .bind(profile_id)
        .bind(entity_id)
        .bind(&norm_tag)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed deleting user tag: {e}")))?;

        self.sync_entity_tags_to_fts(profile_id, entity_id).await
    }

    /// Lists all tags persisted across profiles for hydration.
    pub async fn list_all_persisted_tags(&self) -> Result<Vec<PersistedMediaTag>, UMHError> {
        sqlx::query_as::<_, PersistedMediaTag>(
            "SELECT profile_id, entity_id, tag, created_at FROM media_user_tags ORDER BY created_at ASC;",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed loading persisted tags: {e}")))
    }

    async fn sync_entity_tags_to_fts(
        &self,
        profile_id: &str,
        entity_id: &str,
    ) -> Result<(), UMHError> {
        let tags: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT tag FROM media_user_tags WHERE entity_id = ? ORDER BY tag ASC;",
        )
        .bind(entity_id)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed fetching tags for FTS sync: {e}")))?;

        let _ = profile_id;
        let tags_joined = tags.join(", ");
        let fts_rowid: Option<Option<i64>> =
            sqlx::query_scalar("SELECT fts_rowid FROM media_search_meta WHERE entity_id = ?;")
                .bind(entity_id)
                .fetch_optional(self.db.read_pool())
                .await
                .map_err(|e| {
                    UMHError::Database(format!("Failed reading FTS rowid for tags: {e}"))
                })?;

        sqlx::query("UPDATE media_search_meta SET tags_csv = ? WHERE entity_id = ?;")
            .bind(&tags_joined)
            .bind(entity_id)
            .execute(self.db.write_pool())
            .await
            .map_err(|e| UMHError::Database(format!("Failed updating search meta tags: {e}")))?;

        if let Some(Some(rid)) = fts_rowid {
            sqlx::query("UPDATE media_fts_index SET tags = ? WHERE rowid = ?;")
                .bind(&tags_joined)
                .bind(rid)
                .execute(self.db.write_pool())
                .await
                .map_err(|e| UMHError::Database(format!("Failed updating FTS tags: {e}")))?;
        }
        Ok(())
    }
}
