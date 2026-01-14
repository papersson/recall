//! Shared types for frontend-backend communication

use serde::{Deserialize, Serialize};

// ============================================================================
// Deck Types
// ============================================================================

/// Deck settings
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DeckSettings {
    pub new_cards_per_day: u16,
    pub desired_retention: f32,
}

/// A deck with its settings
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Deck {
    pub id: String,
    pub name: String,
    pub settings: DeckSettings,
    pub created_at: String,
}

/// Card counts for a deck
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CardCounts {
    pub total: u32,
    pub new: u32,
    pub learning: u32,
    pub review: u32,
    pub relearning: u32,
    pub mature: u32,
}

/// Deck with card counts (flattened response from get_decks)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeckWithCounts {
    pub id: String,
    pub name: String,
    pub settings: DeckSettings,
    pub created_at: String,
    // Card counts are flattened in the JSON
    pub total: u32,
    pub new: u32,
    pub learning: u32,
    pub review: u32,
    pub relearning: u32,
    pub mature: u32,
}

// ============================================================================
// Note Types
// ============================================================================

/// Note type for card creation
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NoteType {
    Basic {
        front: String,
        back: String,
        reversed: bool,
    },
    Cloze {
        text: String,
    },
}

/// Input for creating a note
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateNoteInput {
    pub deck_id: String,
    pub note_type: NoteType,
}

/// Result of note creation
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreateNoteResult {
    pub note: Note,
    pub cards_created: usize,
    pub warnings: Vec<String>,
}

/// A note (source data for cards)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub deck_id: String,
    pub note_type: NoteType,
    pub created_at: String,
    pub updated_at: String,
}

// ============================================================================
// Card Types
// ============================================================================

/// Card for display
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardDisplay {
    pub id: String,
    pub note_id: String,
    pub front: String,
    pub back: String,
    pub state: String,
    pub due: String,
    pub interval_days: u32,
}

// ============================================================================
// Review Types
// ============================================================================

/// Study session info
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudySession {
    pub deck_id: String,
    pub deck_name: String,
    pub new_available: u16,
    pub new_limit_remaining: u16,
    pub due_count: u32,
    pub learning_count: u32,
    pub estimated_minutes: u8,
}

/// Card for review with full content
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCard {
    pub id: String,
    pub note_id: String,
    pub front: String,
    pub back: String,
    pub state: String,
}

/// Review submission input
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReviewInput {
    pub deck_id: String,
    pub card_id: String,
    pub rating: String,
    pub response_time_ms: Option<u32>,
}

/// Result of review submission
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewResult {
    pub card_id: String,
    pub new_state: String,
    pub next_due: String,
    pub interval_days: f32,
    pub session_complete: bool,
}

// ============================================================================
// Stats Types
// ============================================================================

/// Progress statistics
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Progress {
    pub total_cards: u32,
    pub cards_new: u32,
    pub cards_learning: u32,
    pub cards_review: u32,
    pub cards_mature: u32,
    pub streak_days: u32,
    pub streak_start: Option<String>,
    pub total_reviews: u64,
    pub total_time_seconds: u64,
    pub retention_rate_30d: Option<f32>,
}
