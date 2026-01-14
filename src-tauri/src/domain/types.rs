//! Core domain types as specified in SPEC Section 4

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ============================================================================
// Identifiers
// ============================================================================

pub type CardId = Uuid;
pub type DeckId = Uuid;
pub type NoteId = Uuid;

// ============================================================================
// Content Types
// ============================================================================

/// Plain text that may contain `{{c1::cloze}}` markers
pub type RichText = String;

// ============================================================================
// Note Types
// ============================================================================

/// A note generates one or more cards
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NoteType {
    /// Basic front → back card
    Basic {
        front: RichText,
        back: RichText,
        /// If true, also generate back → front card
        reversed: bool,
    },
    /// Cloze deletion card with `{{c1::...}}`, `{{c2::...}}` markers
    Cloze {
        /// Contains `{{c1::...}}`, `{{c2::...}}`, etc.
        text: RichText,
    },
}

/// Source data that generates one or more cards
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub deck_id: DeckId,
    pub note_type: NoteType,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ============================================================================
// Card Types
// ============================================================================

/// A reviewable item derived from a Note
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub id: CardId,
    pub note_id: NoteId,
    /// 0 for basic, 0/1/2... for cloze indices or reversed
    pub card_ordinal: u8,
    pub scheduling: SchedulingState,
}

/// FSRS scheduling state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchedulingState {
    pub due: DateTime<Utc>,
    /// Days until 90% retention (FSRS stability)
    pub stability: f32,
    /// 0.0 (easy) to 1.0 (hard)
    pub difficulty: f32,
    /// Days since last review
    pub elapsed_days: u32,
    /// Days that were scheduled
    pub scheduled_days: u32,
    /// Total successful reviews
    pub reps: u32,
    /// Times forgotten (rated Again)
    pub lapses: u32,
    pub state: LearningState,
}

impl Default for SchedulingState {
    fn default() -> Self {
        Self {
            due: Utc::now(),
            stability: 0.0,
            difficulty: 0.0,
            elapsed_days: 0,
            scheduled_days: 0,
            reps: 0,
            lapses: 0,
            state: LearningState::New,
        }
    }
}

/// Card learning state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LearningState {
    /// Never reviewed
    New,
    /// Initial learning (short intervals)
    Learning,
    /// Graduated to long-term review
    Review,
    /// Forgot, back to short intervals
    Relearning,
}

impl LearningState {
    /// Convert to database integer representation
    #[must_use]
    pub const fn to_db_int(self) -> i32 {
        match self {
            Self::New => 0,
            Self::Learning => 1,
            Self::Review => 2,
            Self::Relearning => 3,
        }
    }

    /// Convert from database integer representation
    #[must_use]
    pub const fn from_db_int(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::New),
            1 => Some(Self::Learning),
            2 => Some(Self::Review),
            3 => Some(Self::Relearning),
            _ => None,
        }
    }
}

// ============================================================================
// Review Types
// ============================================================================

/// User rating for a review
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rating {
    /// Did not recall - reset
    Again,
    /// Recalled correctly - standard interval
    Good,
    /// Recalled instantly - extended interval
    Easy,
}

impl Rating {
    /// Convert to database integer representation
    #[must_use]
    pub const fn to_db_int(self) -> i32 {
        match self {
            Self::Again => 1,
            Self::Good => 3,
            Self::Easy => 4,
        }
    }

    /// Convert from database integer representation
    #[must_use]
    pub const fn from_db_int(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::Again),
            3 => Some(Self::Good),
            4 => Some(Self::Easy),
            _ => None,
        }
    }
}

/// Record of a review event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewLog {
    pub id: Uuid,
    pub card_id: CardId,
    pub rating: Rating,
    pub reviewed_at: DateTime<Utc>,
    pub response_time_ms: Option<u32>,
    pub scheduled_days: u32,
    pub elapsed_days: u32,
    pub state_before: LearningState,
    pub state_after: LearningState,
}

// ============================================================================
// Deck Types
// ============================================================================

/// A flat container of cards
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deck {
    pub id: DeckId,
    /// Non-empty, max 100 chars
    pub name: String,
    pub settings: DeckSettings,
    pub created_at: DateTime<Utc>,
}

/// Deck-specific settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeckSettings {
    /// Default: 20, range: 0-9999
    pub new_cards_per_day: u16,
    /// Default: 0.90, range: 0.70-0.97
    pub desired_retention: f32,
}

impl Default for DeckSettings {
    fn default() -> Self {
        Self {
            new_cards_per_day: 20,
            desired_retention: 0.90,
        }
    }
}

// ============================================================================
// Session Types
// ============================================================================

/// Information about a study session
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudySession {
    pub deck_id: DeckId,
    pub deck_name: String,
    /// New cards available today
    pub new_available: u16,
    /// How many more new cards allowed today
    pub new_limit_remaining: u16,
    /// Cards due for review
    pub due_count: u32,
    /// Cards in learning/relearning
    pub learning_count: u32,
    /// Based on 8 seconds per card average
    pub estimated_minutes: u8,
}

/// Result of submitting a review
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewResult {
    pub card_id: CardId,
    pub new_state: LearningState,
    pub next_due: DateTime<Utc>,
    /// For display: "Next review in X days"
    pub interval_days: f32,
    /// True if no more cards in session
    pub session_complete: bool,
}

// ============================================================================
// Progress/Statistics
// ============================================================================

/// Progress statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Progress {
    pub total_cards: u32,
    pub cards_new: u32,
    pub cards_learning: u32,
    pub cards_review: u32,
    /// Cards with interval > 21 days
    pub cards_mature: u32,
    /// Consecutive days with at least 1 review
    pub streak_days: u32,
    pub streak_start: Option<DateTime<Utc>>,
    pub total_reviews: u64,
    pub total_time_seconds: u64,
    /// None if less than 30 days of data
    pub retention_rate_30d: Option<f32>,
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learning_state_roundtrip() {
        for state in [
            LearningState::New,
            LearningState::Learning,
            LearningState::Review,
            LearningState::Relearning,
        ] {
            let db_int = state.to_db_int();
            let recovered = LearningState::from_db_int(db_int).unwrap();
            assert_eq!(state, recovered);
        }
    }

    #[test]
    fn rating_roundtrip() {
        for rating in [Rating::Again, Rating::Good, Rating::Easy] {
            let db_int = rating.to_db_int();
            let recovered = Rating::from_db_int(db_int).unwrap();
            assert_eq!(rating, recovered);
        }
    }

    #[test]
    fn default_deck_settings() {
        let settings = DeckSettings::default();
        assert_eq!(settings.new_cards_per_day, 20);
        assert!((settings.desired_retention - 0.90).abs() < 0.001);
    }

    #[test]
    fn default_scheduling_state() {
        let state = SchedulingState::default();
        assert_eq!(state.state, LearningState::New);
        assert_eq!(state.reps, 0);
        assert_eq!(state.lapses, 0);
    }
}
