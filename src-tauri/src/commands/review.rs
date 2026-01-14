//! Review-related Tauri commands

use crate::domain::{
    estimate_study_minutes, render_card_back, render_card_front, CardId, DeckId, LearningState,
    Rating, ReviewLog, ReviewResult, StudySession,
};
use crate::AppState;
use chrono::Utc;
use serde::Serialize;
use tauri::State;
use uuid::Uuid;

/// Card ready for review
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewCard {
    pub id: String,
    pub note_id: String,
    pub front: String,
    pub back: String,
    pub state: String,
}

/// Get study session info for a deck
#[tauri::command]
pub fn get_study_session(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<StudySession, String> {
    let deck_id: DeckId = Uuid::parse_str(&deck_id).map_err(|e| e.to_string())?;
    let now = Utc::now();

    let db = state.db.lock().map_err(|e| e.to_string())?;

    let deck = db.get_deck(deck_id).map_err(|e| e.to_string())?;
    let counts = db.get_deck_card_counts(deck_id).unwrap_or_default();

    // Get new cards available (respecting daily limit)
    let new_available = counts.new.min(u32::from(deck.settings.new_cards_per_day)) as u16;

    // Count due cards
    let due_cards = db.get_due_cards(deck_id, now).map_err(|e| e.to_string())?;
    let due_count = due_cards.len() as u32;

    // Count learning cards
    let learning_cards = db
        .get_learning_cards(deck_id, now)
        .map_err(|e| e.to_string())?;
    let learning_count = learning_cards.len() as u32;

    let estimated_minutes =
        estimate_study_minutes(u32::from(new_available), due_count, learning_count);

    Ok(StudySession {
        deck_id,
        deck_name: deck.name,
        new_available,
        new_limit_remaining: new_available,
        due_count,
        learning_count,
        estimated_minutes,
    })
}

/// Get next card for review
#[tauri::command]
pub fn get_next_review_card(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<Option<ReviewCard>, String> {
    let deck_id: DeckId = Uuid::parse_str(&deck_id).map_err(|e| e.to_string())?;
    let now = Utc::now();

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let deck = db.get_deck(deck_id).map_err(|e| e.to_string())?;

    // Priority: learning/relearning > due > new
    let learning_cards = db
        .get_learning_cards(deck_id, now)
        .map_err(|e| e.to_string())?;
    if let Some(card) = learning_cards.first() {
        let note = db.get_note(card.note_id).map_err(|e| e.to_string())?;
        return Ok(Some(ReviewCard {
            id: card.id.to_string(),
            note_id: card.note_id.to_string(),
            front: render_card_front(&note, card),
            back: render_card_back(&note, card),
            state: format!("{:?}", card.scheduling.state),
        }));
    }

    // Due cards
    let due_cards = db.get_due_cards(deck_id, now).map_err(|e| e.to_string())?;
    if let Some(card) = due_cards.first() {
        let note = db.get_note(card.note_id).map_err(|e| e.to_string())?;
        return Ok(Some(ReviewCard {
            id: card.id.to_string(),
            note_id: card.note_id.to_string(),
            front: render_card_front(&note, card),
            back: render_card_back(&note, card),
            state: format!("{:?}", card.scheduling.state),
        }));
    }

    // New cards (respecting limit)
    let new_cards = db
        .get_new_cards(deck_id, u32::from(deck.settings.new_cards_per_day))
        .map_err(|e| e.to_string())?;
    if let Some(card) = new_cards.first() {
        let note = db.get_note(card.note_id).map_err(|e| e.to_string())?;
        return Ok(Some(ReviewCard {
            id: card.id.to_string(),
            note_id: card.note_id.to_string(),
            front: render_card_front(&note, card),
            back: render_card_back(&note, card),
            state: format!("{:?}", card.scheduling.state),
        }));
    }

    // No cards available
    Ok(None)
}

/// Submit a review
#[tauri::command]
pub fn submit_review(
    state: State<'_, AppState>,
    card_id: String,
    rating: String,
    response_time_ms: Option<u32>,
) -> Result<ReviewResult, String> {
    let card_id: CardId = Uuid::parse_str(&card_id).map_err(|e| e.to_string())?;
    let rating = match rating.to_lowercase().as_str() {
        "again" => Rating::Again,
        "good" => Rating::Good,
        "easy" => Rating::Easy,
        _ => return Err("Invalid rating".to_string()),
    };

    let db = state.db.lock().map_err(|e| e.to_string())?;
    let mut card = db.get_card(card_id).map_err(|e| e.to_string())?;

    let state_before = card.scheduling.state;

    // Use the FSRS scheduler to compute new scheduling state
    // For now, use a simple implementation
    let (new_state, interval_days) = compute_next_state(&card.scheduling, rating);

    let now = Utc::now();
    card.scheduling.state = new_state;
    card.scheduling.due = now + chrono::Duration::days(i64::from(interval_days as u32));
    card.scheduling.scheduled_days = interval_days as u32;
    card.scheduling.elapsed_days = 0;
    card.scheduling.reps += 1;
    if rating == Rating::Again {
        card.scheduling.lapses += 1;
    }

    // Update card in database
    db.update_card_scheduling(card_id, &card.scheduling)
        .map_err(|e| e.to_string())?;

    // Log the review
    let log = ReviewLog {
        id: Uuid::new_v4(),
        card_id,
        rating,
        reviewed_at: now,
        response_time_ms,
        scheduled_days: interval_days as u32,
        elapsed_days: 0,
        state_before,
        state_after: new_state,
    };
    db.log_review(&log).map_err(|e| e.to_string())?;

    // Update stats
    let learned_new = state_before == LearningState::New;
    db.update_daily_stats(response_time_ms, learned_new)
        .map_err(|e| e.to_string())?;
    db.update_streak().map_err(|e| e.to_string())?;

    Ok(ReviewResult {
        card_id,
        new_state,
        next_due: card.scheduling.due,
        interval_days: interval_days as f32,
        session_complete: false, // Will be updated by frontend
    })
}

/// Simple state transition logic (will be replaced by FSRS)
fn compute_next_state(
    current: &crate::domain::SchedulingState,
    rating: Rating,
) -> (LearningState, u16) {
    use LearningState::*;

    match (current.state, rating) {
        // New cards
        (New, Rating::Again) => (Learning, 1),     // 1 minute
        (New, Rating::Good) => (Learning, 10),     // 10 minutes
        (New, Rating::Easy) => (Review, 4 * 1440), // 4 days

        // Learning cards
        (Learning, Rating::Again) => (Learning, 1),
        (Learning, Rating::Good) => (Review, 1440), // 1 day
        (Learning, Rating::Easy) => (Review, 4 * 1440),

        // Review cards
        (Review, Rating::Again) => (Relearning, 10),
        (Review, Rating::Good) => {
            let next_interval = (current.scheduled_days as f32 * 2.5).min(365.0 * 1440.0) as u16;
            (Review, next_interval.max(1440))
        }
        (Review, Rating::Easy) => {
            let next_interval = (current.scheduled_days as f32 * 3.5).min(365.0 * 1440.0) as u16;
            (Review, next_interval.max(1440))
        }

        // Relearning cards
        (Relearning, Rating::Again) => (Relearning, 1),
        (Relearning, Rating::Good) => (Review, 1440),
        (Relearning, Rating::Easy) => (Review, 4 * 1440),
    }
}
