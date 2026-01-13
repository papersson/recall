//! Statistics-related Tauri commands

use crate::domain::Progress;
use crate::AppState;
use chrono::Utc;
use tauri::State;

/// Get overall progress statistics
#[tauri::command]
pub fn get_progress(state: State<'_, AppState>) -> Result<Progress, String> {
    let db = state.db.lock().map_err(|e| e.to_string())?;

    // Get all decks and aggregate card counts
    let decks = db.get_all_decks().map_err(|e| e.to_string())?;

    let mut total_cards = 0u32;
    let mut cards_new = 0u32;
    let mut cards_learning = 0u32;
    let mut cards_review = 0u32;
    let mut cards_mature = 0u32;

    for deck in &decks {
        let counts = db.get_deck_card_counts(deck.id).unwrap_or_default();
        total_cards += counts.total;
        cards_new += counts.new;
        cards_learning += counts.learning + counts.relearning;
        cards_review += counts.review;
        cards_mature += counts.mature;
    }

    let streak_days = db.get_streak_days().unwrap_or(0);
    let retention_rate_30d = db.calculate_retention_rate(30).unwrap_or(None);

    // Get total reviews and time
    let reviews = db
        .get_reviews_since(Utc::now() - chrono::Duration::days(365))
        .unwrap_or_default();
    let total_reviews = reviews.len() as u64;
    let total_time_seconds: u64 = reviews
        .iter()
        .filter_map(|r| r.response_time_ms)
        .map(|ms| u64::from(ms) / 1000)
        .sum();

    Ok(Progress {
        total_cards,
        cards_new,
        cards_learning,
        cards_review,
        cards_mature,
        streak_days,
        streak_start: None, // TODO: implement
        total_reviews,
        total_time_seconds,
        retention_rate_30d,
    })
}
