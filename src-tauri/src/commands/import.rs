//! Import-related Tauri commands

use crate::import::{import_apkg, ImportStage};
use crate::AppState;
use serde::Serialize;
use std::path::Path;
use tauri::State;

/// Import result for frontend
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResultResponse {
    pub deck_name: String,
    pub cards_imported: u32,
    pub media_imported: u32,
    pub notes_skipped: u32,
}

/// Import an Anki .apkg file
#[tauri::command]
pub fn import_anki_deck(
    state: State<'_, AppState>,
    path: String,
    deck_name: Option<String>,
) -> Result<ImportResultResponse, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;

    let result = import_apkg(&db, Path::new(&path), deck_name.as_deref(), |progress| {
        // For now, we just log progress
        // TODO: Emit Tauri events for real-time progress updates
        match progress.stage {
            ImportStage::Extracting => {
                tracing::info!("Extracting APKG file...");
            }
            ImportStage::ParsingDatabase => {
                tracing::info!("Parsing Anki database...");
            }
            ImportStage::ImportingCards => {
                tracing::info!(
                    "Importing cards: {}/{}",
                    progress.cards_processed,
                    progress.cards_total
                );
            }
            ImportStage::ImportingMedia => {
                tracing::info!(
                    "Importing media: {}/{}",
                    progress.media_processed,
                    progress.media_total
                );
            }
            ImportStage::Complete => {
                tracing::info!("Import complete!");
            }
            ImportStage::Failed(ref msg) => {
                tracing::error!("Import failed: {}", msg);
            }
            ImportStage::Finalizing => {
                tracing::info!("Finalizing import...");
            }
        }
    })
    .map_err(|e| e.to_string())?;

    Ok(ImportResultResponse {
        deck_name: result.deck_name,
        cards_imported: result.cards_imported,
        media_imported: result.media_imported,
        notes_skipped: result.notes_skipped,
    })
}
