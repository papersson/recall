//! Import-related Tauri commands (placeholder)

use serde::Serialize;

/// Import progress information
#[derive(Debug, Serialize)]
pub struct ImportProgress {
    pub stage: String,
    pub cards_processed: u32,
    pub cards_total: u32,
    pub media_processed: u32,
    pub media_total: u32,
}

/// Import result
#[derive(Debug, Serialize)]
pub struct ImportResult {
    pub deck_id: String,
    pub cards_imported: u32,
    pub media_imported: u32,
    pub notes_skipped: u32,
}

// Import commands will be implemented in Phase 4
