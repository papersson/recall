//! Anki .apkg file handling
//!
//! APKG files are ZIP archives containing:
//! - collection.anki2 (SQLite database)
//! - media (JSON file mapping media names)
//! - 0, 1, 2, ... (media files)

use crate::db::Database;
use crate::domain::{create_cards_from_note, NoteType};
use crate::import::parser::{parse_models, parse_notes, AnkiNote};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use thiserror::Error;
use zip::ZipArchive;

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

    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("Database error: {0}")]
    Database(String),

    #[error("Import cancelled")]
    Cancelled,
}

/// Import progress stage
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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
#[derive(Debug, Clone, Serialize)]
pub struct ImportProgress {
    pub stage: ImportStage,
    pub cards_processed: u32,
    pub cards_total: u32,
    pub media_processed: u32,
    pub media_total: u32,
}

impl ImportProgress {
    fn new(stage: ImportStage) -> Self {
        Self {
            stage,
            cards_processed: 0,
            cards_total: 0,
            media_processed: 0,
            media_total: 0,
        }
    }
}

/// Import result
#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub deck_name: String,
    pub cards_imported: u32,
    pub media_imported: u32,
    pub notes_skipped: u32,
}

/// Extract an .apkg file to a temporary directory
fn extract_apkg(path: &Path) -> Result<tempfile::TempDir, ImportError> {
    let file = File::open(path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            ImportError::FileNotFound(path.display().to_string())
        } else {
            ImportError::Io(e)
        }
    })?;

    let reader = BufReader::new(file);
    let mut archive = ZipArchive::new(reader)?;

    // Verify collection.anki2 exists
    if archive.by_name("collection.anki2").is_err() {
        return Err(ImportError::InvalidFormat(
            "Missing collection.anki2 database".to_string(),
        ));
    }

    let temp_dir = tempfile::tempdir()?;

    // Extract all files
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let outpath = temp_dir.path().join(file.name());

        if file.name().ends_with('/') {
            fs::create_dir_all(&outpath)?;
        } else {
            if let Some(parent) = outpath.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut outfile = File::create(&outpath)?;
            io::copy(&mut file, &mut outfile)?;
        }
    }

    Ok(temp_dir)
}

/// Parse the media mapping file
fn parse_media_mapping(temp_dir: &Path) -> Result<HashMap<String, String>, ImportError> {
    let media_path = temp_dir.join("media");

    if !media_path.exists() {
        // No media file means no media to import
        return Ok(HashMap::new());
    }

    let mut file = File::open(&media_path)?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)?;

    let mapping: HashMap<String, String> = serde_json::from_str(&contents)?;
    Ok(mapping)
}

/// Get the deck name from the Anki database
fn get_deck_name(conn: &Connection) -> Result<String, ImportError> {
    let decks_json: String = conn.query_row("SELECT decks FROM col", [], |row| row.get(0))?;

    let decks: HashMap<String, serde_json::Value> = serde_json::from_str(&decks_json)?;

    // Find the first non-default deck, or use "Default" if only default exists
    for (id, deck) in &decks {
        if id != "1" {
            // 1 is the default deck ID in Anki
            if let Some(name) = deck.get("name").and_then(|n| n.as_str()) {
                return Ok(name.to_string());
            }
        }
    }

    // Fall back to first deck name or "Imported"
    for deck in decks.values() {
        if let Some(name) = deck.get("name").and_then(|n| n.as_str()) {
            return Ok(name.to_string());
        }
    }

    Ok("Imported".to_string())
}

/// Get the models JSON from the Anki database
fn get_models_json(conn: &Connection) -> Result<String, ImportError> {
    let models: String = conn.query_row("SELECT models FROM col", [], |row| row.get(0))?;
    Ok(models)
}

/// Get media directory for storing imported media
fn get_media_dir() -> Result<PathBuf, ImportError> {
    let data_dir = Database::default_data_dir()
        .ok_or_else(|| ImportError::Io(io::Error::new(io::ErrorKind::NotFound, "No data dir")))?;
    let media_dir = data_dir.join("media");
    fs::create_dir_all(&media_dir)?;
    Ok(media_dir)
}

/// Copy media files from temp dir to app media directory
fn copy_media_files<F>(
    temp_dir: &Path,
    media_mapping: &HashMap<String, String>,
    progress: &F,
    base_progress: ImportProgress,
) -> Result<u32, ImportError>
where
    F: Fn(ImportProgress),
{
    let media_dir = get_media_dir()?;
    let total = media_mapping.len() as u32;
    let mut copied = 0u32;

    for (numbered_name, original_name) in media_mapping {
        let src = temp_dir.join(numbered_name);
        if src.exists() {
            let dst = media_dir.join(original_name);
            // Only copy if not already exists (avoid duplicates)
            if !dst.exists() {
                fs::copy(&src, &dst)?;
            }
            copied += 1;

            if copied % 100 == 0 {
                let mut prog = base_progress.clone();
                prog.media_processed = copied;
                prog.media_total = total;
                progress(prog);
            }
        }
    }

    Ok(copied)
}

/// Convert Anki note type to Recall note type with media path rewriting
fn convert_note_with_media(
    note: &AnkiNote,
    model: &crate::import::parser::AnkiModel,
) -> Option<NoteType> {
    use crate::import::parser::convert_anki_note;

    let note_type = convert_anki_note(note, model)?;

    // Rewrite media paths in the content
    match note_type {
        NoteType::Basic {
            front,
            back,
            reversed,
        } => Some(NoteType::Basic {
            front: rewrite_media_paths(&front),
            back: rewrite_media_paths(&back),
            reversed,
        }),
        NoteType::Cloze { text } => Some(NoteType::Cloze {
            text: rewrite_media_paths(&text),
        }),
    }
}

/// Rewrite media paths to use local file paths
/// Converts <img src="filename.jpg"> to asset://localhost/media/filename.jpg (Tauri asset protocol)
fn rewrite_media_paths(content: &str) -> String {
    // We'll keep the original filenames but note that Tauri needs to serve them
    // For now, just pass through - media display will be handled in frontend
    content.to_string()
}

/// Import an Anki .apkg file
///
/// # Errors
/// Returns error if import fails
pub fn import_apkg<F>(
    db: &Database,
    path: &Path,
    deck_name: Option<&str>,
    progress: F,
) -> Result<ImportResult, ImportError>
where
    F: Fn(ImportProgress),
{
    // Stage 1: Extract ZIP
    progress(ImportProgress::new(ImportStage::Extracting));
    let temp_dir = extract_apkg(path)?;

    // Stage 2: Parse database
    progress(ImportProgress::new(ImportStage::ParsingDatabase));
    let anki_db_path = temp_dir.path().join("collection.anki2");
    let anki_conn = Connection::open(&anki_db_path)
        .map_err(|e| ImportError::Corrupt(format!("Could not open Anki database: {e}")))?;

    // Parse models and notes
    let models_json = get_models_json(&anki_conn)?;
    let models = parse_models(&models_json)?;
    let notes = parse_notes(&anki_conn)?;

    // Get deck name
    let deck_name = match deck_name {
        Some(name) => name.to_string(),
        None => get_deck_name(&anki_conn)?,
    };

    // Parse media mapping
    let media_mapping = parse_media_mapping(temp_dir.path())?;

    // Stage 3: Create deck and import cards
    let mut card_progress = ImportProgress {
        stage: ImportStage::ImportingCards,
        cards_processed: 0,
        cards_total: notes.len() as u32,
        media_processed: 0,
        media_total: media_mapping.len() as u32,
    };
    progress(card_progress.clone());

    // Create or find deck
    let deck = db
        .create_deck(&deck_name)
        .map_err(|e| ImportError::Database(e.to_string()))?;

    let mut cards_imported = 0u32;
    let mut notes_skipped = 0u32;

    for (i, anki_note) in notes.iter().enumerate() {
        // Find the model for this note
        let Some(model) = models.get(&anki_note.model_id) else {
            notes_skipped += 1;
            continue;
        };

        // Convert to our note type
        let Some(note_type) = convert_note_with_media(anki_note, model) else {
            notes_skipped += 1;
            continue;
        };

        // Create the note in our database
        let Ok(note) = db.create_note(deck.id, note_type) else {
            notes_skipped += 1;
            continue;
        };

        // Generate and create cards
        let cards = create_cards_from_note(&note);
        for card in &cards {
            if db.create_card(card).is_ok() {
                cards_imported += 1;
            }
        }

        // Report progress every 50 notes
        if i % 50 == 0 {
            card_progress.cards_processed = (i + 1) as u32;
            progress(card_progress.clone());
        }
    }

    // Stage 4: Import media files
    let media_progress = ImportProgress {
        stage: ImportStage::ImportingMedia,
        cards_processed: card_progress.cards_total,
        cards_total: card_progress.cards_total,
        media_processed: 0,
        media_total: media_mapping.len() as u32,
    };
    progress(media_progress.clone());

    let media_imported =
        copy_media_files(temp_dir.path(), &media_mapping, &progress, media_progress)?;

    // Stage 5: Complete
    progress(ImportProgress {
        stage: ImportStage::Complete,
        cards_processed: card_progress.cards_total,
        cards_total: card_progress.cards_total,
        media_processed: media_imported,
        media_total: media_mapping.len() as u32,
    });

    Ok(ImportResult {
        deck_name,
        cards_imported,
        media_imported,
        notes_skipped,
    })
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_apkg_file_not_found() {
        let result = extract_apkg(Path::new("/nonexistent/file.apkg"));
        assert!(matches!(result, Err(ImportError::FileNotFound(_))));
    }

    #[test]
    fn parse_empty_media_mapping() {
        let temp_dir = tempfile::tempdir().unwrap();
        let result = parse_media_mapping(temp_dir.path()).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn parse_valid_media_mapping() {
        let temp_dir = tempfile::tempdir().unwrap();
        let media_path = temp_dir.path().join("media");
        fs::write(&media_path, r#"{"0": "image.jpg", "1": "audio.mp3"}"#).unwrap();

        let result = parse_media_mapping(temp_dir.path()).unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result.get("0"), Some(&"image.jpg".to_string()));
        assert_eq!(result.get("1"), Some(&"audio.mp3".to_string()));
    }
}
