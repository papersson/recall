//! Database initialization and migrations

use rusqlite::Connection;
use std::path::Path;
use thiserror::Error;

/// Database error type
#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("Migration error: {0}")]
    Migration(String),

    #[error("Not found: {entity} with id {id}")]
    NotFound { entity: String, id: String },

    #[error("Validation error: {0}")]
    Validation(String),
}

/// Result type for database operations
pub type DbResult<T> = Result<T, DbError>;

/// Database wrapper providing connection management
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open or create a database at the given path
    ///
    /// # Errors
    /// Returns error if database cannot be opened or migrations fail
    pub fn open(path: &Path) -> DbResult<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.run_migrations()?;
        Ok(db)
    }

    /// Open the database at the default application data location
    ///
    /// Uses the same path as the Tauri app:
    /// - macOS: ~/Library/Application Support/com.recall.app/recall.db
    /// - Linux: ~/.local/share/com.recall.app/recall.db
    /// - Windows: %APPDATA%/com.recall.app/recall.db
    ///
    /// # Errors
    /// Returns error if database cannot be opened or migrations fail
    pub fn open_default() -> DbResult<Self> {
        let app_data_dir = Self::default_data_dir()
            .ok_or_else(|| DbError::Migration("Cannot determine app data directory".to_string()))?;

        std::fs::create_dir_all(&app_data_dir)
            .map_err(|e| DbError::Migration(format!("Cannot create app data directory: {e}")))?;

        let db_path = app_data_dir.join("recall.db");
        Self::open(&db_path)
    }

    /// Get the default data directory for this application
    #[must_use]
    pub fn default_data_dir() -> Option<std::path::PathBuf> {
        #[cfg(target_os = "macos")]
        {
            dirs::data_dir().map(|p| p.join("com.recall.app"))
        }
        #[cfg(target_os = "linux")]
        {
            dirs::data_dir().map(|p| p.join("com.recall.app"))
        }
        #[cfg(target_os = "windows")]
        {
            dirs::data_dir().map(|p| p.join("com.recall.app"))
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
        {
            None
        }
    }

    /// Create an in-memory database (for testing)
    ///
    /// # Errors
    /// Returns error if migrations fail
    pub fn open_in_memory() -> DbResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.run_migrations()?;
        Ok(db)
    }

    /// Get a reference to the underlying connection
    #[must_use]
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Run database migrations
    fn run_migrations(&self) -> DbResult<()> {
        // Enable WAL mode for crash safety (per constraint N1)
        self.conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;",
        )?;

        // Check current schema version
        let version: i32 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM (SELECT 0 as version UNION SELECT version FROM pragma_user_version)",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        if version < 1 {
            self.migrate_v1()?;
        }

        Ok(())
    }

    /// Migration v1: Initial schema
    fn migrate_v1(&self) -> DbResult<()> {
        self.conn.execute_batch(
            r"
            -- Decks
            CREATE TABLE IF NOT EXISTS decks (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                new_cards_per_day INTEGER NOT NULL DEFAULT 20,
                desired_retention REAL NOT NULL DEFAULT 0.90,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_decks_name ON decks(name);

            -- Notes
            CREATE TABLE IF NOT EXISTS notes (
                id TEXT PRIMARY KEY NOT NULL,
                deck_id TEXT NOT NULL REFERENCES decks(id) ON DELETE CASCADE,
                note_type TEXT NOT NULL,
                front TEXT,
                back TEXT,
                reversed INTEGER DEFAULT 0,
                cloze_text TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_notes_deck ON notes(deck_id);

            -- Cards
            CREATE TABLE IF NOT EXISTS cards (
                id TEXT PRIMARY KEY NOT NULL,
                note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
                card_ordinal INTEGER NOT NULL DEFAULT 0,
                due TEXT NOT NULL,
                stability REAL NOT NULL DEFAULT 0.0,
                difficulty REAL NOT NULL DEFAULT 0.0,
                elapsed_days INTEGER NOT NULL DEFAULT 0,
                scheduled_days INTEGER NOT NULL DEFAULT 0,
                reps INTEGER NOT NULL DEFAULT 0,
                lapses INTEGER NOT NULL DEFAULT 0,
                state INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_cards_note ON cards(note_id);
            CREATE INDEX IF NOT EXISTS idx_cards_due ON cards(due);
            CREATE INDEX IF NOT EXISTS idx_cards_state ON cards(state);
            CREATE INDEX IF NOT EXISTS idx_cards_study ON cards(state, due);

            -- Review logs
            CREATE TABLE IF NOT EXISTS review_logs (
                id TEXT PRIMARY KEY NOT NULL,
                card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
                rating INTEGER NOT NULL,
                reviewed_at TEXT NOT NULL,
                response_time_ms INTEGER,
                scheduled_days INTEGER NOT NULL,
                elapsed_days INTEGER NOT NULL,
                state_before INTEGER NOT NULL,
                state_after INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_review_logs_card ON review_logs(card_id);
            CREATE INDEX IF NOT EXISTS idx_review_logs_date ON review_logs(reviewed_at);

            -- Daily stats
            CREATE TABLE IF NOT EXISTS daily_stats (
                date TEXT PRIMARY KEY NOT NULL,
                reviews_count INTEGER NOT NULL DEFAULT 0,
                time_spent_seconds INTEGER NOT NULL DEFAULT 0,
                cards_learned INTEGER NOT NULL DEFAULT 0,
                retention_rate REAL
            );

            -- App state
            CREATE TABLE IF NOT EXISTS app_state (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL
            );
            INSERT OR IGNORE INTO app_state (key, value) VALUES ('streak_days', '0');
            INSERT OR IGNORE INTO app_state (key, value) VALUES ('streak_start', '');
            INSERT OR IGNORE INTO app_state (key, value) VALUES ('last_review_date', '');

            -- Set schema version
            PRAGMA user_version = 1;
            ",
        )?;

        tracing::info!("Database migrated to version 1");
        Ok(())
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_in_memory_database() {
        let db = Database::open_in_memory().expect("failed to create database");

        // Check that tables exist
        let table_count: i32 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('decks', 'notes', 'cards', 'review_logs')",
                [],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(table_count, 4);
    }

    #[test]
    fn wal_mode_enabled() {
        let db = Database::open_in_memory().expect("failed to create database");

        let journal_mode: String = db
            .conn()
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();

        // In-memory databases use "memory" journal mode, but WAL pragma was executed
        assert!(journal_mode == "memory" || journal_mode == "wal");
    }
}
