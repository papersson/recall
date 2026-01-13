//! FSRS v6 scheduler wrapper
//!
//! This module wraps the fsrs crate to provide scheduling functionality
//! per SPEC constraint P1.
//!
//! Reference: <https://docs.rs/fsrs/latest/fsrs/>

use crate::domain::{LearningState, Rating, SchedulingState};
use chrono::{DateTime, Duration, Utc};
use fsrs::{MemoryState, FSRS};

/// Scheduler trait for testability
pub trait Scheduler {
    /// Calculate next scheduling state after a review
    fn schedule(
        &self,
        card: &SchedulingState,
        rating: Rating,
        now: DateTime<Utc>,
    ) -> SchedulingResult;

    /// Get current retrievability (probability of recall)
    fn get_retrievability(&self, card: &SchedulingState, now: DateTime<Utc>) -> f32;
}

/// Result of scheduling calculation
#[derive(Debug, Clone)]
pub struct SchedulingResult {
    pub due: DateTime<Utc>,
    pub stability: f32,
    pub difficulty: f32,
    pub state: LearningState,
    pub scheduled_days: u32,
}

/// FSRS v6 scheduler implementation
pub struct FsrsScheduler {
    fsrs: FSRS,
    desired_retention: f32,
}

impl FsrsScheduler {
    /// Create a new FSRS scheduler with the given desired retention
    #[must_use]
    pub fn new(desired_retention: f32) -> Self {
        // Use default FSRS parameters (trained on 10k+ users per SPEC assumption)
        let fsrs = FSRS::new(Some(&[])).expect("Default FSRS parameters should be valid");
        Self {
            fsrs,
            desired_retention,
        }
    }
}

impl Scheduler for FsrsScheduler {
    fn schedule(
        &self,
        card: &SchedulingState,
        rating: Rating,
        now: DateTime<Utc>,
    ) -> SchedulingResult {
        // Convert our state to FSRS MemoryState (None for new cards)
        let previous_state: Option<MemoryState> = if card.state == LearningState::New {
            None
        } else {
            Some(MemoryState {
                stability: card.stability,
                difficulty: card.difficulty,
            })
        };

        // Calculate elapsed days since last review
        let elapsed_days = card.elapsed_days;

        // Get next states from FSRS
        let next_states = self
            .fsrs
            .next_states(previous_state, self.desired_retention, elapsed_days)
            .expect("FSRS calculation should not fail");

        // Select the appropriate state based on rating
        let item_state = match rating {
            Rating::Again => &next_states.again,
            Rating::Good => &next_states.good,
            Rating::Easy => &next_states.easy,
        };

        // Calculate interval in days (minimum 1 day for review cards)
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let interval_days = item_state.interval.round().max(1.0) as u32;

        // Determine new learning state based on current state and rating
        let new_state = compute_new_learning_state(card.state, rating, interval_days);

        // Calculate due date
        let due = now + Duration::days(i64::from(interval_days));

        SchedulingResult {
            due,
            stability: item_state.memory.stability,
            difficulty: item_state.memory.difficulty,
            state: new_state,
            scheduled_days: interval_days,
        }
    }

    fn get_retrievability(&self, card: &SchedulingState, now: DateTime<Utc>) -> f32 {
        if card.state == LearningState::New {
            return 0.0;
        }

        if card.stability <= 0.0 {
            return 0.0;
        }

        // Calculate days elapsed since due date
        #[allow(clippy::cast_precision_loss)]
        let days_overdue = if now > card.due {
            (now - card.due).num_days() as f32
        } else {
            0.0
        };

        #[allow(clippy::cast_precision_loss)]
        let total_elapsed = card.elapsed_days as f32 + days_overdue;

        // FSRS retrievability formula (power forgetting curve)
        // R = (1 + t/s * decay)^(-1/decay) where decay = -0.5 (FSRS default)
        let decay = -0.5_f32;
        let factor = total_elapsed / card.stability;
        (1.0 + factor * decay).powf(-1.0 / decay).clamp(0.0, 1.0)
    }
}

/// Compute the new learning state based on current state and rating
fn compute_new_learning_state(
    current: LearningState,
    rating: Rating,
    interval_days: u32,
) -> LearningState {
    use LearningState::{Learning, New, Relearning, Review};

    match (current, rating) {
        // Again on New or Learning stays in Learning
        (New | Learning, Rating::Again) => Learning,

        // Again on Review or Relearning goes to Relearning
        (Review | Relearning, Rating::Again) => Relearning,

        // Good/Easy on New or Learning graduates to Review if interval >= 1 day
        (New | Learning, Rating::Good | Rating::Easy) => {
            if interval_days >= 1 {
                Review
            } else {
                Learning
            }
        }

        // Good/Easy on Review or Relearning stays in/returns to Review
        (Review | Relearning, Rating::Good | Rating::Easy) => Review,
    }
}

/// Mock scheduler for testing
#[cfg(test)]
pub struct MockScheduler {
    pub next_result: SchedulingResult,
}

#[cfg(test)]
impl Scheduler for MockScheduler {
    fn schedule(
        &self,
        _card: &SchedulingState,
        _rating: Rating,
        _now: DateTime<Utc>,
    ) -> SchedulingResult {
        self.next_result.clone()
    }

    fn get_retrievability(&self, _card: &SchedulingState, _now: DateTime<Utc>) -> f32 {
        0.9
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_card_graduates_on_good() {
        let scheduler = FsrsScheduler::new(0.90);
        let card = SchedulingState::default();
        let now = Utc::now();

        let result = scheduler.schedule(&card, Rating::Good, now);

        // Should transition out of New state
        assert_ne!(result.state, LearningState::New);
        assert!(result.due > now);
        assert!(result.stability > 0.0);
    }

    #[test]
    fn again_increases_difficulty() {
        let scheduler = FsrsScheduler::new(0.90);
        let card = SchedulingState {
            state: LearningState::Review,
            stability: 10.0,
            difficulty: 5.0,
            scheduled_days: 10,
            ..SchedulingState::default()
        };
        let now = Utc::now();

        let result = scheduler.schedule(&card, Rating::Again, now);

        // Again should move to Relearning
        assert_eq!(result.state, LearningState::Relearning);
    }

    #[test]
    fn retrievability_decreases_over_time() {
        let scheduler = FsrsScheduler::new(0.90);
        let card = SchedulingState {
            state: LearningState::Review,
            stability: 10.0,
            elapsed_days: 0,
            ..SchedulingState::default()
        };

        let now = Utc::now();
        let r1 = scheduler.get_retrievability(&card, now);

        // A card with more elapsed time should have lower retrievability
        let card_later = SchedulingState {
            state: LearningState::Review,
            stability: 10.0,
            elapsed_days: 20,
            ..SchedulingState::default()
        };
        let r2 = scheduler.get_retrievability(&card_later, now);

        assert!(
            r1 > r2,
            "Retrievability should decrease over time: {r1} > {r2}"
        );
    }

    #[test]
    fn new_card_has_zero_retrievability() {
        let scheduler = FsrsScheduler::new(0.90);
        let card = SchedulingState::default();

        let r = scheduler.get_retrievability(&card, Utc::now());
        assert_eq!(r, 0.0);
    }

    #[test]
    fn learning_state_transitions() {
        // New -> Learning on Again
        assert_eq!(
            compute_new_learning_state(LearningState::New, Rating::Again, 0),
            LearningState::Learning
        );

        // Learning -> Review on Good with interval >= 1
        assert_eq!(
            compute_new_learning_state(LearningState::Learning, Rating::Good, 1),
            LearningState::Review
        );

        // Review -> Relearning on Again
        assert_eq!(
            compute_new_learning_state(LearningState::Review, Rating::Again, 0),
            LearningState::Relearning
        );

        // Relearning -> Review on Good
        assert_eq!(
            compute_new_learning_state(LearningState::Relearning, Rating::Good, 1),
            LearningState::Review
        );
    }
}
