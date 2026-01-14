//! Card database operations

use super::schema::{Database, DbError, DbResult};
use crate::domain::{Card, CardId, DeckId, LearningState, NoteId, SchedulingState};
use chrono::{DateTime, Utc};
use rusqlite::params;
use uuid::Uuid;

impl Database {
    /// Create a card
    ///
    /// # Errors
    /// Returns error if card cannot be created
    pub fn create_card(&self, card: &Card) -> DbResult<()> {
        self.conn().execute(
            "INSERT INTO cards (id, note_id, card_ordinal, due, stability, difficulty, elapsed_days, scheduled_days, reps, lapses, state)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                card.id.to_string(),
                card.note_id.to_string(),
                card.card_ordinal,
                card.scheduling.due.to_rfc3339(),
                card.scheduling.stability,
                card.scheduling.difficulty,
                card.scheduling.elapsed_days,
                card.scheduling.scheduled_days,
                card.scheduling.reps,
                card.scheduling.lapses,
                card.scheduling.state.to_db_int(),
            ],
        )?;

        Ok(())
    }

    /// Get a card by ID
    ///
    /// # Errors
    /// Returns error if query fails or card not found
    pub fn get_card(&self, id: CardId) -> DbResult<Card> {
        let mut stmt = self.conn().prepare(
            "SELECT id, note_id, card_ordinal, due, stability, difficulty, elapsed_days, scheduled_days, reps, lapses, state
             FROM cards
             WHERE id = ?1",
        )?;

        stmt.query_row([id.to_string()], Self::row_to_card)
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => DbError::NotFound {
                    entity: "Card".to_string(),
                    id: id.to_string(),
                },
                other => DbError::Sqlite(other),
            })
    }

    /// Get all cards for a note
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_cards_for_note(&self, note_id: NoteId) -> DbResult<Vec<Card>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, note_id, card_ordinal, due, stability, difficulty, elapsed_days, scheduled_days, reps, lapses, state
             FROM cards
             WHERE note_id = ?1
             ORDER BY card_ordinal",
        )?;

        let cards = stmt
            .query_map([note_id.to_string()], Self::row_to_card)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(cards)
    }

    /// Get cards for a deck with pagination
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_cards_for_deck(&self, deck_id: DeckId) -> DbResult<Vec<Card>> {
        self.get_cards_for_deck_paginated(deck_id, 100, 0)
    }

    /// Get cards for a deck with limit and offset
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_cards_for_deck_paginated(
        &self,
        deck_id: DeckId,
        limit: u32,
        offset: u32,
    ) -> DbResult<Vec<Card>> {
        let mut stmt = self.conn().prepare(
            "SELECT c.id, c.note_id, c.card_ordinal, c.due, c.stability, c.difficulty, c.elapsed_days, c.scheduled_days, c.reps, c.lapses, c.state
             FROM cards c
             JOIN notes n ON c.note_id = n.id
             WHERE n.deck_id = ?1
             ORDER BY c.due
             LIMIT ?2 OFFSET ?3",
        )?;

        let cards = stmt
            .query_map(
                params![deck_id.to_string(), limit, offset],
                Self::row_to_card,
            )?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(cards)
    }

    /// Get due cards for a deck (cards where due <= now)
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_due_cards(&self, deck_id: DeckId, now: DateTime<Utc>) -> DbResult<Vec<Card>> {
        let mut stmt = self.conn().prepare(
            "SELECT c.id, c.note_id, c.card_ordinal, c.due, c.stability, c.difficulty, c.elapsed_days, c.scheduled_days, c.reps, c.lapses, c.state
             FROM cards c
             JOIN notes n ON c.note_id = n.id
             WHERE n.deck_id = ?1 AND c.state != 0 AND c.due <= ?2
             ORDER BY c.due",
        )?;

        let cards = stmt
            .query_map(
                params![deck_id.to_string(), now.to_rfc3339()],
                Self::row_to_card,
            )?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(cards)
    }

    /// Get new cards for a deck (cards with state = New)
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_new_cards(&self, deck_id: DeckId, limit: u32) -> DbResult<Vec<Card>> {
        let mut stmt = self.conn().prepare(
            "SELECT c.id, c.note_id, c.card_ordinal, c.due, c.stability, c.difficulty, c.elapsed_days, c.scheduled_days, c.reps, c.lapses, c.state
             FROM cards c
             JOIN notes n ON c.note_id = n.id
             WHERE n.deck_id = ?1 AND c.state = 0
             ORDER BY c.due
             LIMIT ?2",
        )?;

        let cards = stmt
            .query_map(params![deck_id.to_string(), limit], Self::row_to_card)?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(cards)
    }

    /// Get learning/relearning cards for a deck
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_learning_cards(&self, deck_id: DeckId, now: DateTime<Utc>) -> DbResult<Vec<Card>> {
        let mut stmt = self.conn().prepare(
            "SELECT c.id, c.note_id, c.card_ordinal, c.due, c.stability, c.difficulty, c.elapsed_days, c.scheduled_days, c.reps, c.lapses, c.state
             FROM cards c
             JOIN notes n ON c.note_id = n.id
             WHERE n.deck_id = ?1 AND c.state IN (1, 3) AND c.due <= ?2
             ORDER BY c.due",
        )?;

        let cards = stmt
            .query_map(
                params![deck_id.to_string(), now.to_rfc3339()],
                Self::row_to_card,
            )?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(cards)
    }

    /// Update card scheduling state
    ///
    /// # Errors
    /// Returns error if update fails
    pub fn update_card_scheduling(&self, id: CardId, scheduling: &SchedulingState) -> DbResult<()> {
        let rows = self.conn().execute(
            "UPDATE cards SET due = ?1, stability = ?2, difficulty = ?3, elapsed_days = ?4, scheduled_days = ?5, reps = ?6, lapses = ?7, state = ?8
             WHERE id = ?9",
            params![
                scheduling.due.to_rfc3339(),
                scheduling.stability,
                scheduling.difficulty,
                scheduling.elapsed_days,
                scheduling.scheduled_days,
                scheduling.reps,
                scheduling.lapses,
                scheduling.state.to_db_int(),
                id.to_string(),
            ],
        )?;

        if rows == 0 {
            return Err(DbError::NotFound {
                entity: "Card".to_string(),
                id: id.to_string(),
            });
        }

        Ok(())
    }

    /// Delete a card
    ///
    /// # Errors
    /// Returns error if delete fails
    pub fn delete_card(&self, id: CardId) -> DbResult<()> {
        let rows = self
            .conn()
            .execute("DELETE FROM cards WHERE id = ?1", [id.to_string()])?;

        if rows == 0 {
            return Err(DbError::NotFound {
                entity: "Card".to_string(),
                id: id.to_string(),
            });
        }

        Ok(())
    }

    /// Count new cards for a deck
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn count_new_cards(&self, deck_id: DeckId) -> DbResult<u32> {
        let mut stmt = self.conn().prepare(
            "SELECT COUNT(*) FROM cards c
             JOIN notes n ON c.note_id = n.id
             WHERE n.deck_id = ?1 AND c.state = 0",
        )?;

        stmt.query_row([deck_id.to_string()], |row| row.get(0))
            .map_err(DbError::Sqlite)
    }

    /// Helper to convert a row to a Card
    fn row_to_card(row: &rusqlite::Row) -> rusqlite::Result<Card> {
        let id_str: String = row.get(0)?;
        let note_id_str: String = row.get(1)?;
        let due_str: String = row.get(3)?;
        let state_int: i32 = row.get(10)?;

        Ok(Card {
            id: Uuid::parse_str(&id_str).unwrap_or_default(),
            note_id: Uuid::parse_str(&note_id_str).unwrap_or_default(),
            card_ordinal: row.get(2)?,
            scheduling: SchedulingState {
                due: DateTime::parse_from_rfc3339(&due_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                stability: row.get(4)?,
                difficulty: row.get(5)?,
                elapsed_days: row.get(6)?,
                scheduled_days: row.get(7)?,
                reps: row.get(8)?,
                lapses: row.get(9)?,
                state: LearningState::from_db_int(state_int).unwrap_or(LearningState::New),
            },
        })
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::NoteType;

    fn setup_db() -> (Database, DeckId, NoteId) {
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
        (db, deck.id, note.id)
    }

    #[test]
    fn create_and_get_card() {
        let (db, _deck_id, note_id) = setup_db();

        let card = Card {
            id: Uuid::new_v4(),
            note_id,
            card_ordinal: 0,
            scheduling: SchedulingState::default(),
        };

        db.create_card(&card).unwrap();
        let retrieved = db.get_card(card.id).unwrap();

        assert_eq!(retrieved.id, card.id);
        assert_eq!(retrieved.note_id, note_id);
        assert_eq!(retrieved.card_ordinal, 0);
    }

    #[test]
    fn update_card_scheduling() {
        let (db, _deck_id, note_id) = setup_db();

        let card = Card {
            id: Uuid::new_v4(),
            note_id,
            card_ordinal: 0,
            scheduling: SchedulingState::default(),
        };

        db.create_card(&card).unwrap();

        let new_scheduling = SchedulingState {
            state: LearningState::Review,
            reps: 5,
            stability: 10.0,
            difficulty: 0.3,
            ..SchedulingState::default()
        };

        db.update_card_scheduling(card.id, &new_scheduling).unwrap();

        let updated = db.get_card(card.id).unwrap();
        assert_eq!(updated.scheduling.state, LearningState::Review);
        assert_eq!(updated.scheduling.reps, 5);
    }

    #[test]
    fn get_new_cards() {
        let (db, deck_id, note_id) = setup_db();

        // Create a new card
        let card = Card {
            id: Uuid::new_v4(),
            note_id,
            card_ordinal: 0,
            scheduling: SchedulingState::default(), // state = New
        };
        db.create_card(&card).unwrap();

        let new_cards = db.get_new_cards(deck_id, 10).unwrap();
        assert_eq!(new_cards.len(), 1);
    }
}
