//! Deck-related Tauri commands

use crate::db::DeckCardCounts;
use crate::domain::{
    validate_deck_name, validate_new_cards_limit, validate_retention, Deck, DeckId, DeckSettings,
};
use crate::AppState;
use serde::Serialize;
use tauri::State;
use uuid::Uuid;

/// Deck with card counts for display
#[derive(Debug, Serialize)]
pub struct DeckWithCounts {
    #[serde(flatten)]
    pub deck: Deck,
    #[serde(flatten)]
    pub card_counts: DeckCardCounts,
}

impl serde::Serialize for DeckCardCounts {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("DeckCardCounts", 6)?;
        s.serialize_field("total", &self.total)?;
        s.serialize_field("new", &self.new)?;
        s.serialize_field("learning", &self.learning)?;
        s.serialize_field("review", &self.review)?;
        s.serialize_field("relearning", &self.relearning)?;
        s.serialize_field("mature", &self.mature)?;
        s.end()
    }
}

/// Create a new deck
#[tauri::command]
pub fn create_deck(state: State<'_, AppState>, name: String) -> Result<Deck, String> {
    validate_deck_name(&name).map_err(|e| e.to_string())?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.create_deck(&name).map_err(|e| e.to_string())
}

/// Get all decks with card counts
#[tauri::command]
pub fn get_decks(state: State<'_, AppState>) -> Result<Vec<DeckWithCounts>, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let decks = db.get_all_decks().map_err(|e| e.to_string())?;

    let mut result = Vec::with_capacity(decks.len());
    for deck in decks {
        let counts = db.get_deck_card_counts(deck.id).unwrap_or_default();
        result.push(DeckWithCounts {
            deck,
            card_counts: counts,
        });
    }

    Ok(result)
}

/// Get a single deck by ID
#[tauri::command]
pub fn get_deck(state: State<'_, AppState>, id: String) -> Result<DeckWithCounts, String> {
    let deck_id: DeckId = Uuid::parse_str(&id).map_err(|e| e.to_string())?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let deck = db.get_deck(deck_id).map_err(|e| e.to_string())?;
    let counts = db.get_deck_card_counts(deck_id).unwrap_or_default();

    Ok(DeckWithCounts {
        deck,
        card_counts: counts,
    })
}

/// Update deck settings
#[tauri::command]
pub fn update_deck_settings(
    state: State<'_, AppState>,
    id: String,
    new_cards_per_day: u16,
    desired_retention: f32,
) -> Result<(), String> {
    let deck_id: DeckId = Uuid::parse_str(&id).map_err(|e| e.to_string())?;

    validate_new_cards_limit(new_cards_per_day).map_err(|e| e.to_string())?;
    validate_retention(desired_retention).map_err(|e| e.to_string())?;

    let settings = DeckSettings {
        new_cards_per_day,
        desired_retention,
    };

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.update_deck_settings(deck_id, &settings)
        .map_err(|e| e.to_string())
}

/// Delete a deck
#[tauri::command]
pub fn delete_deck(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let deck_id: DeckId = Uuid::parse_str(&id).map_err(|e| e.to_string())?;

    let db = state.db.lock().map_err(|e| e.to_string())?;
    db.delete_deck(deck_id).map_err(|e| e.to_string())
}
