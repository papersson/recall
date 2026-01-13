//! Card-related Tauri commands

use crate::domain::{
    create_cards_from_note, render_card_back, render_card_front, validate_note, CardId, DeckId,
    Note, NoteId, NoteType, QualityWarning,
};
use crate::AppState;
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

/// Input for creating a new note
#[derive(Debug, Deserialize)]
pub struct CreateNoteInput {
    pub deck_id: String,
    pub note_type: NoteType,
}

/// Card with rendered content for display
#[derive(Debug, Serialize)]
pub struct CardDisplay {
    pub id: String,
    pub note_id: String,
    pub front: String,
    pub back: String,
    pub state: String,
    pub due: String,
    pub interval_days: u32,
}

/// Result of note creation with any warnings
#[derive(Debug, Serialize)]
pub struct CreateNoteResult {
    pub note: Note,
    pub cards_created: usize,
    pub warnings: Vec<String>,
}

/// Create a new note with cards
#[tauri::command]
pub fn create_note(
    state: State<'_, AppState>,
    input: CreateNoteInput,
) -> Result<CreateNoteResult, String> {
    let deck_id: DeckId = Uuid::parse_str(&input.deck_id).map_err(|e| e.to_string())?;

    // Validate
    validate_note(&input.note_type).map_err(|e| e.to_string())?;

    // Check for quality warnings
    let warnings: Vec<String> = crate::domain::check_quality_warnings(&input.note_type)
        .iter()
        .map(QualityWarning::message)
        .map(String::from)
        .collect();

    let db = state.db.lock().map_err(|e| e.to_string())?;

    // Create note
    let note = db
        .create_note(deck_id, input.note_type)
        .map_err(|e| e.to_string())?;

    // Generate and create cards
    let cards = create_cards_from_note(&note);
    let cards_created = cards.len();

    for card in &cards {
        db.create_card(card).map_err(|e| e.to_string())?;
    }

    Ok(CreateNoteResult {
        note,
        cards_created,
        warnings,
    })
}

/// Get cards for a deck
#[tauri::command]
pub fn get_cards_for_deck(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<Vec<CardDisplay>, String> {
    let deck_id: DeckId = Uuid::parse_str(&deck_id).map_err(|e| e.to_string())?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let cards = db.get_cards_for_deck(deck_id).map_err(|e| e.to_string())?;

    let mut result = Vec::with_capacity(cards.len());
    for card in cards {
        let note = db.get_note(card.note_id).map_err(|e| e.to_string())?;
        result.push(CardDisplay {
            id: card.id.to_string(),
            note_id: card.note_id.to_string(),
            front: render_card_front(&note, &card),
            back: render_card_back(&note, &card),
            state: format!("{:?}", card.scheduling.state),
            due: card.scheduling.due.to_rfc3339(),
            interval_days: card.scheduling.scheduled_days,
        });
    }

    Ok(result)
}

/// Get a single card
#[tauri::command]
pub fn get_card(state: State<'_, AppState>, id: String) -> Result<CardDisplay, String> {
    let card_id: CardId = Uuid::parse_str(&id).map_err(|e| e.to_string())?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let card = db.get_card(card_id).map_err(|e| e.to_string())?;
    let note = db.get_note(card.note_id).map_err(|e| e.to_string())?;

    Ok(CardDisplay {
        id: card.id.to_string(),
        note_id: card.note_id.to_string(),
        front: render_card_front(&note, &card),
        back: render_card_back(&note, &card),
        state: format!("{:?}", card.scheduling.state),
        due: card.scheduling.due.to_rfc3339(),
        interval_days: card.scheduling.scheduled_days,
    })
}

/// Delete a note (and its cards)
#[tauri::command]
pub fn delete_note(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let note_id: NoteId = Uuid::parse_str(&id).map_err(|e| e.to_string())?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_note(note_id).map_err(|e| e.to_string())
}
