//! Review log database operations

use super::schema::{Database, DbResult};
use crate::domain::{CardId, LearningState, Rating, ReviewLog};
use chrono::{DateTime, Utc};
use rusqlite::params;
use uuid::Uuid;

impl Database {
    /// Log a review
    ///
    /// # Errors
    /// Returns error if log cannot be created
    pub fn log_review(&self, log: &ReviewLog) -> DbResult<()> {
        self.conn().execute(
            "INSERT INTO review_logs (id, card_id, rating, reviewed_at, response_time_ms, scheduled_days, elapsed_days, state_before, state_after)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                log.id.to_string(),
                log.card_id.to_string(),
                log.rating.to_db_int(),
                log.reviewed_at.to_rfc3339(),
                log.response_time_ms,
                log.scheduled_days,
                log.elapsed_days,
                log.state_before.to_db_int(),
                log.state_after.to_db_int(),
            ],
        )?;

        Ok(())
    }

    /// Get review logs for a card
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_reviews_for_card(&self, card_id: CardId) -> DbResult<Vec<ReviewLog>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, card_id, rating, reviewed_at, response_time_ms, scheduled_days, elapsed_days, state_before, state_after
             FROM review_logs
             WHERE card_id = ?1
             ORDER BY reviewed_at DESC",
        )?;

        let logs = stmt
            .query_map([card_id.to_string()], Self::row_to_review_log)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(logs)
    }

    /// Get review count for today
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_today_review_count(&self) -> DbResult<u32> {
        let today = Utc::now().date_naive();
        let start = today.and_hms_opt(0, 0, 0).unwrap();
        let end = today.and_hms_opt(23, 59, 59).unwrap();

        let count: u32 = self.conn().query_row(
            "SELECT COUNT(*) FROM review_logs WHERE reviewed_at >= ?1 AND reviewed_at <= ?2",
            params![
                DateTime::<Utc>::from_naive_utc_and_offset(start, Utc).to_rfc3339(),
                DateTime::<Utc>::from_naive_utc_and_offset(end, Utc).to_rfc3339(),
            ],
            |row| row.get(0),
        )?;

        Ok(count)
    }

    /// Get reviews since a date
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_reviews_since(&self, since: DateTime<Utc>) -> DbResult<Vec<ReviewLog>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, card_id, rating, reviewed_at, response_time_ms, scheduled_days, elapsed_days, state_before, state_after
             FROM review_logs
             WHERE reviewed_at >= ?1
             ORDER BY reviewed_at",
        )?;

        let logs = stmt
            .query_map([since.to_rfc3339()], Self::row_to_review_log)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(logs)
    }

    /// Calculate retention rate for the last N days
    ///
    /// # Errors
    /// Returns error if query fails
    #[allow(clippy::cast_precision_loss)]
    pub fn calculate_retention_rate(&self, days: u32) -> DbResult<Option<f32>> {
        let since = Utc::now() - chrono::Duration::days(i64::from(days));

        let mut stmt = self.conn().prepare(
            "SELECT rating, COUNT(*) FROM review_logs
             WHERE reviewed_at >= ?1 AND state_before IN (2, 3)
             GROUP BY rating",
        )?;

        let mut total = 0u32;
        let mut correct = 0u32;

        let rows = stmt.query_map([since.to_rfc3339()], |row| {
            let rating: i32 = row.get(0)?;
            let count: u32 = row.get(1)?;
            Ok((rating, count))
        })?;

        for row in rows {
            let (rating, count) = row?;
            total += count;
            // Good (3) and Easy (4) are correct recalls
            if rating == 3 || rating == 4 {
                correct += count;
            }
        }

        if total == 0 {
            Ok(None)
        } else {
            Ok(Some(correct as f32 / total as f32))
        }
    }

    /// Update daily stats after a review
    ///
    /// # Errors
    /// Returns error if update fails
    pub fn update_daily_stats(
        &self,
        response_time_ms: Option<u32>,
        learned_new: bool,
    ) -> DbResult<()> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let time_seconds = response_time_ms.unwrap_or(0) / 1000;
        let learned_count = if learned_new { 1 } else { 0 };

        self.conn().execute(
            "INSERT INTO daily_stats (date, reviews_count, time_spent_seconds, cards_learned)
             VALUES (?1, 1, ?2, ?3)
             ON CONFLICT(date) DO UPDATE SET
                reviews_count = reviews_count + 1,
                time_spent_seconds = time_spent_seconds + ?2,
                cards_learned = cards_learned + ?3",
            params![today, time_seconds, learned_count],
        )?;

        Ok(())
    }

    /// Get streak days
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_streak_days(&self) -> DbResult<u32> {
        let value: String = self.conn().query_row(
            "SELECT value FROM app_state WHERE key = 'streak_days'",
            [],
            |row| row.get(0),
        )?;

        Ok(value.parse().unwrap_or(0))
    }

    /// Update streak after a review
    ///
    /// # Errors
    /// Returns error if update fails
    pub fn update_streak(&self) -> DbResult<()> {
        let today = Utc::now().format("%Y-%m-%d").to_string();

        let last_review_date: String = self
            .conn()
            .query_row(
                "SELECT value FROM app_state WHERE key = 'last_review_date'",
                [],
                |row| row.get(0),
            )
            .unwrap_or_default();

        if last_review_date == today {
            // Already reviewed today, no change
            return Ok(());
        }

        // Check if yesterday was the last review
        let yesterday = (Utc::now() - chrono::Duration::days(1))
            .format("%Y-%m-%d")
            .to_string();

        if last_review_date == yesterday {
            // Continuing streak
            self.conn().execute(
                "UPDATE app_state SET value = CAST(CAST(value AS INTEGER) + 1 AS TEXT) WHERE key = 'streak_days'",
                [],
            )?;
        } else if last_review_date.is_empty() {
            // First ever review
            self.conn().execute(
                "UPDATE app_state SET value = '1' WHERE key = 'streak_days'",
                [],
            )?;
            self.conn().execute(
                "UPDATE app_state SET value = ?1 WHERE key = 'streak_start'",
                [&today],
            )?;
        } else {
            // Streak broken, reset to 1 (per SPEC INV-2: resets to 1, not 0)
            self.conn().execute(
                "UPDATE app_state SET value = '1' WHERE key = 'streak_days'",
                [],
            )?;
            self.conn().execute(
                "UPDATE app_state SET value = ?1 WHERE key = 'streak_start'",
                [&today],
            )?;
        }

        // Update last review date
        self.conn().execute(
            "UPDATE app_state SET value = ?1 WHERE key = 'last_review_date'",
            [&today],
        )?;

        Ok(())
    }

    /// Helper to convert a row to a ReviewLog
    fn row_to_review_log(row: &rusqlite::Row) -> rusqlite::Result<ReviewLog> {
        let id_str: String = row.get(0)?;
        let card_id_str: String = row.get(1)?;
        let rating_int: i32 = row.get(2)?;
        let reviewed_str: String = row.get(3)?;
        let state_before_int: i32 = row.get(7)?;
        let state_after_int: i32 = row.get(8)?;

        Ok(ReviewLog {
            id: Uuid::parse_str(&id_str).unwrap_or_default(),
            card_id: Uuid::parse_str(&card_id_str).unwrap_or_default(),
            rating: Rating::from_db_int(rating_int).unwrap_or(Rating::Good),
            reviewed_at: DateTime::parse_from_rfc3339(&reviewed_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
            response_time_ms: row.get(4)?,
            scheduled_days: row.get(5)?,
            elapsed_days: row.get(6)?,
            state_before: LearningState::from_db_int(state_before_int)
                .unwrap_or(LearningState::New),
            state_after: LearningState::from_db_int(state_after_int).unwrap_or(LearningState::New),
        })
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{NoteType, SchedulingState};

    fn setup_db() -> (Database, CardId) {
        let db = Database::open_in_memory().expect("failed to create test database");
        let deck = db.create_deck("Test").unwrap();
        let note = db
            .create_note(
                deck.id,
                NoteType::Basic {
                    front: "test".to_string(),
                    back: "test".to_string(),
                    reversed: false,
                },
            )
            .unwrap();
        let card = crate::domain::Card {
            id: Uuid::new_v4(),
            note_id: note.id,
            card_ordinal: 0,
            scheduling: SchedulingState::default(),
        };
        db.create_card(&card).unwrap();
        (db, card.id)
    }

    #[test]
    fn log_and_retrieve_review() {
        let (db, card_id) = setup_db();

        let log = ReviewLog {
            id: Uuid::new_v4(),
            card_id,
            rating: Rating::Good,
            reviewed_at: Utc::now(),
            response_time_ms: Some(2500),
            scheduled_days: 1,
            elapsed_days: 0,
            state_before: LearningState::New,
            state_after: LearningState::Learning,
        };

        db.log_review(&log).unwrap();

        let logs = db.get_reviews_for_card(card_id).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].rating, Rating::Good);
        assert_eq!(logs[0].response_time_ms, Some(2500));
    }

    #[test]
    fn streak_increments() {
        let db = Database::open_in_memory().expect("failed to create test database");

        // First review starts streak at 1
        db.update_streak().unwrap();
        assert_eq!(db.get_streak_days().unwrap(), 1);
    }
}
