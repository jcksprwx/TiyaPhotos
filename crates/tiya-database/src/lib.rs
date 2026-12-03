//! SQLite + SQLx persistence layer for Tiya Photos (indexes, albums, favorites, recents, settings).

use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use std::path::{Path, PathBuf};
use tiya_core::{Dimensions, ImageFormat, TiyaError, TiyaResult};
use tiya_gallery::GalleryItem;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumRecord {
    pub id: i64,
    pub name: String,
    pub photo_count: i64,
}

/// Handle to the Tiya Photos SQLite database pool.
#[derive(Clone, Debug)]
pub struct Database {
    pool: SqlitePool,
}

impl Database {
    /// Open or create the SQLite database at `db_path` with WAL mode enabled and run migrations.
    pub async fn connect(db_path: &Path) -> TiyaResult<Self> {
        if let Some(parent) = db_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let opts = SqliteConnectOptions::new()
            .filename(db_path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);

        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(opts)
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;

        let db = Self { pool };
        db.migrate().await?;
        Ok(db)
    }

    /// Open an in-memory SQLite database (useful for tests) and run migrations.
    pub async fn connect_in_memory() -> TiyaResult<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;
        let db = Self { pool };
        db.migrate().await?;
        Ok(db)
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Execute embedded SQLite schema migrations.
    pub async fn migrate(&self) -> TiyaResult<()> {
        sqlx::migrate!("../../migrations")
            .run(&self.pool)
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))
    }

    /// Run SQLite integrity check for safe database verification/recovery.
    pub async fn integrity_check(&self) -> TiyaResult<bool> {
        let row: (String,) = sqlx::query_as("PRAGMA integrity_check")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(row.0.eq_ignore_ascii_case("ok"))
    }

    /// Record or update a monitored folder.
    pub async fn upsert_folder(&self, path: &Path, now_unix: i64) -> TiyaResult<()> {
        let path_str = path.to_string_lossy().to_string();
        sqlx::query(
            "INSERT INTO folders (path, recursive, added_at, last_scanned_at)
             VALUES (?, 1, ?, ?)
             ON CONFLICT(path) DO UPDATE SET last_scanned_at = excluded.last_scanned_at",
        )
        .bind(path_str)
        .bind(now_unix)
        .bind(now_unix)
        .execute(&self.pool)
        .await
        .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(())
    }

    /// Batch-upsert scanned photo references in a single transaction.
    pub async fn upsert_photos_batch(&self, items: &[GalleryItem]) -> TiyaResult<()> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;

        for item in items {
            let path_str = item.path.to_string_lossy().to_string();
            let fmt_str = format!("{:?}", item.format);
            let w = item.dimensions.map(|d| d.width as i64);
            let h = item.dimensions.map(|d| d.height as i64);

            sqlx::query(
                "INSERT INTO photos (path, file_name, format, file_size, width, height, modified_unix_secs, is_favorite, is_trashed)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(path) DO UPDATE SET
                   file_name = excluded.file_name,
                   format = excluded.format,
                   file_size = excluded.file_size,
                   width = COALESCE(excluded.width, photos.width),
                   height = COALESCE(excluded.height, photos.height),
                   modified_unix_secs = excluded.modified_unix_secs",
            )
            .bind(path_str)
            .bind(&item.file_name)
            .bind(fmt_str)
            .bind(item.file_size as i64)
            .bind(w)
            .bind(h)
            .bind(item.modified_unix_secs)
            .bind(item.is_favorite as i64)
            .bind(item.is_trashed as i64)
            .execute(&mut *tx)
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(())
    }

    /// Load all indexed photo records from SQLite.
    pub async fn list_all_photos(&self) -> TiyaResult<Vec<GalleryItem>> {
        let rows = sqlx::query(
            "SELECT path, file_name, file_size, width, height, modified_unix_secs, is_favorite, is_trashed
             FROM photos ORDER BY modified_unix_secs DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| TiyaError::Database(e.to_string()))?;

        Ok(rows.into_iter().filter_map(row_to_gallery_item).collect())
    }

    pub async fn set_favorite(&self, path: &Path, favorite: bool) -> TiyaResult<()> {
        let path_str = path.to_string_lossy().to_string();
        sqlx::query("UPDATE photos SET is_favorite = ? WHERE path = ?")
            .bind(favorite as i64)
            .bind(path_str)
            .execute(&self.pool)
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn set_trashed(&self, path: &Path, trashed: bool) -> TiyaResult<()> {
        let path_str = path.to_string_lossy().to_string();
        sqlx::query("UPDATE photos SET is_trashed = ? WHERE path = ?")
            .bind(trashed as i64)
            .bind(path_str)
            .execute(&self.pool)
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn mark_viewed(&self, path: &Path, viewed_unix: i64) -> TiyaResult<()> {
        let path_str = path.to_string_lossy().to_string();
        sqlx::query("UPDATE photos SET last_viewed_at = ? WHERE path = ?")
            .bind(viewed_unix)
            .bind(path_str)
            .execute(&self.pool)
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn list_recently_viewed(&self, limit: i64) -> TiyaResult<Vec<GalleryItem>> {
        let rows = sqlx::query(
            "SELECT path, file_name, file_size, width, height, modified_unix_secs, is_favorite, is_trashed
             FROM photos WHERE last_viewed_at IS NOT NULL AND is_trashed = 0
             ORDER BY last_viewed_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| TiyaError::Database(e.to_string()))?;

        Ok(rows.into_iter().filter_map(row_to_gallery_item).collect())
    }

    pub async fn create_album(&self, name: &str, now_unix: i64) -> TiyaResult<i64> {
        let res = sqlx::query(
            "INSERT INTO albums (name, created_at) VALUES (?, ?)
             ON CONFLICT(name) DO UPDATE SET name = excluded.name",
        )
        .bind(name.trim())
        .bind(now_unix)
        .execute(&self.pool)
        .await
        .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(res.last_insert_rowid())
    }

    pub async fn list_albums(&self) -> TiyaResult<Vec<AlbumRecord>> {
        let rows = sqlx::query(
            "SELECT a.id, a.name, COUNT(ap.photo_path) AS photo_count
             FROM albums a
             LEFT JOIN album_photos ap ON a.id = ap.album_id
             GROUP BY a.id
             ORDER BY a.name ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| TiyaError::Database(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| AlbumRecord {
                id: r.get("id"),
                name: r.get("name"),
                photo_count: r.get("photo_count"),
            })
            .collect())
    }

    pub async fn add_photo_to_album(&self, album_id: i64, photo_path: &Path) -> TiyaResult<()> {
        let path_str = photo_path.to_string_lossy().to_string();
        sqlx::query("INSERT OR IGNORE INTO album_photos (album_id, photo_path) VALUES (?, ?)")
            .bind(album_id)
            .bind(path_str)
            .execute(&self.pool)
            .await
            .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn save_settings_json(&self, json: &str) -> TiyaResult<()> {
        sqlx::query(
            "INSERT INTO user_settings (key, value_json) VALUES ('app_settings', ?)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
        )
        .bind(json)
        .execute(&self.pool)
        .await
        .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(())
    }

    pub async fn load_settings_json(&self) -> TiyaResult<Option<String>> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT value_json FROM user_settings WHERE key = 'app_settings'")
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| TiyaError::Database(e.to_string()))?;
        Ok(row.map(|r| r.0))
    }
}

fn row_to_gallery_item(r: sqlx::sqlite::SqliteRow) -> Option<GalleryItem> {
    let path_str: String = r.get("path");
    let path = PathBuf::from(path_str);
    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(ImageFormat::from_extension)?;
    let width: Option<i64> = r.get("width");
    let height: Option<i64> = r.get("height");
    let dimensions = match (width, height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Some(Dimensions::new(w as u32, h as u32)),
        _ => None,
    };
    Some(GalleryItem {
        path,
        file_name: r.get("file_name"),
        format,
        file_size: r.get::<i64, _>("file_size").max(0) as u64,
        dimensions,
        modified_unix_secs: r.get("modified_unix_secs"),
        is_favorite: r.get::<i64, _>("is_favorite") != 0,
        is_trashed: r.get::<i64, _>("is_trashed") != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrations_persistence_and_integrity_work() {
        let db = Database::connect_in_memory().await.expect("connect");
        assert!(db.integrity_check().await.expect("integrity"));

        let item = GalleryItem {
            path: PathBuf::from("C:\\Photos\\sunset.arw"),
            file_name: "sunset.arw".into(),
            format: ImageFormat::SonyArw,
            file_size: 42_000_000,
            dimensions: Some(Dimensions::new(6000, 4000)),
            modified_unix_secs: 1_700_000_000,
            is_favorite: false,
            is_trashed: false,
        };
        db.upsert_photos_batch(&[item]).await.expect("upsert");
        db.set_favorite(Path::new("C:\\Photos\\sunset.arw"), true)
            .await
            .expect("fav");
        db.mark_viewed(Path::new("C:\\Photos\\sunset.arw"), 1_700_000_500)
            .await
            .expect("viewed");

        let all = db.list_all_photos().await.expect("list");
        assert_eq!(all.len(), 1);
        assert!(all[0].is_favorite);

        let recent = db.list_recently_viewed(10).await.expect("recent");
        assert_eq!(recent.len(), 1);

        let album_id = db.create_album("Favorites 2026", 1_700_000_600).await.expect("album");
        db.add_photo_to_album(album_id, Path::new("C:\\Photos\\sunset.arw"))
            .await
            .expect("add to album");
        let albums = db.list_albums().await.expect("list albums");
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].photo_count, 1);

        db.save_settings_json("{\"theme\":\"dark\"}").await.expect("save settings");
        let loaded = db.load_settings_json().await.expect("load settings");
        assert_eq!(loaded.as_deref(), Some("{\"theme\":\"dark\"}"));
    }
}
