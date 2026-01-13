//! Anki .apkg file handling
//!
//! APKG files are ZIP archives containing:
//! - collection.anki2 (SQLite database)
//! - media (JSON file mapping media names)
//! - 0, 1, 2, ... (media files)

use std::path::Path;
use thiserror::Error;

/// Import error type
#[derive(Debug, Error)]
pub enum ImportError {
    #[error("File not found: {0}")]
    FileNotFound(String),

    #[error("Invalid Anki package: {0}")]
    InvalidFormat(String),

    #[error("Unsupported Anki version: expected 2.1+, found {0}")]
    UnsupportedVersion(String),

    #[error("Corrupt package: {0}")]
    Corrupt(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("Import cancelled")]
    Cancelled,
}

/// Import progress stage
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportStage {
    Extracting,
    ParsingDatabase,
    ImportingCards,
    ImportingMedia,
    Finalizing,
    Complete,
    Failed(String),
}

/// Import progress information
#[derive(Debug, Clone)]
pub struct ImportProgress {
    pub stage: ImportStage,
    pub cards_processed: u32,
    pub cards_total: u32,
    pub media_processed: u32,
    pub media_total: u32,
}

/// Import result
#[derive(Debug)]
pub struct ImportResult {
    pub deck_name: String,
    pub cards_imported: u32,
    pub media_imported: u32,
    pub notes_skipped: u32,
}

/// Import an Anki .apkg file
///
/// # Errors
/// Returns error if import fails
pub fn import_apkg<F>(
    _path: &Path,
    _deck_name: Option<&str>,
    _progress: F,
) -> Result<ImportResult, ImportError>
where
    F: Fn(ImportProgress),
{
    // TODO: Implement in Phase 4
    Err(ImportError::InvalidFormat(
        "Import not yet implemented".to_string(),
    ))
}
