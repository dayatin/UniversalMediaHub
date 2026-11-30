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
