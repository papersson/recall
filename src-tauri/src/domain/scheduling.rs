//! Session and scheduling logic
//!
//! This module handles study session management and the interface
//! between the domain and the FSRS scheduler.

use super::types::Card;
use chrono::{DateTime, Utc};

/// Calculate estimated study time in minutes
///
/// Based on 8 seconds per card average (per SPEC P3)
#[must_use]
pub fn estimate_study_minutes(new_cards: u32, due_cards: u32, learning_cards: u32) -> u8 {
    let total_cards = new_cards + due_cards + learning_cards;
    let seconds = total_cards * 8;
    let minutes = seconds / 60;
    // Cap at 255 minutes (u8 max)
    minutes.min(255) as u8
}

/// Check if a card is due for review
#[must_use]
pub fn is_card_due(card: &Card, now: DateTime<Utc>) -> bool {
    card.scheduling.due <= now
}

/// Check if a card is mature (interval > 21 days)
#[must_use]
pub fn is_card_mature(card: &Card) -> bool {
    card.scheduling.scheduled_days > 21
}

/// Get the number of days until a card is due
#[must_use]
pub fn days_until_due(card: &Card, now: DateTime<Utc>) -> f32 {
    let diff = card.scheduling.due - now;
    diff.num_seconds() as f32 / 86400.0
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::SchedulingState;
    use uuid::Uuid;

    fn make_card(due: DateTime<Utc>, scheduled_days: u32) -> Card {
        Card {
            id: Uuid::new_v4(),
            note_id: Uuid::new_v4(),
            card_ordinal: 0,
            scheduling: SchedulingState {
                due,
                scheduled_days,
                ..SchedulingState::default()
            },
        }
    }

    #[test]
    fn estimate_minutes_calculation() {
        // 30 cards * 8 seconds = 240 seconds = 4 minutes
        assert_eq!(estimate_study_minutes(10, 15, 5), 4);

        // 0 cards = 0 minutes
        assert_eq!(estimate_study_minutes(0, 0, 0), 0);
    }

    #[test]
    fn card_due_check() {
        let now = Utc::now();
        let past = now - chrono::Duration::hours(1);
        let future = now + chrono::Duration::hours(1);

        let due_card = make_card(past, 1);
        let not_due_card = make_card(future, 1);

        assert!(is_card_due(&due_card, now));
        assert!(!is_card_due(&not_due_card, now));
    }

    #[test]
    fn mature_card_check() {
        let now = Utc::now();
        let young_card = make_card(now, 7);
        let mature_card = make_card(now, 30);

        assert!(!is_card_mature(&young_card));
        assert!(is_card_mature(&mature_card));
    }
}
