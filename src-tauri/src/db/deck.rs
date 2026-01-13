//! Deck database operations

use super::schema::{Database, DbError, DbResult};
use crate::domain::{Deck, DeckId, DeckSettings};
use chrono::{DateTime, Utc};
use rusqlite::params;
use uuid::Uuid;

impl Database {
    /// Create a new deck
    ///
    /// # Errors
    /// Returns error if deck cannot be created
    pub fn create_deck(&self, name: &str) -> DbResult<Deck> {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let settings = DeckSettings::default();

        self.conn().execute(
            "INSERT INTO decks (id, name, new_cards_per_day, desired_retention, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id.to_string(),
                name,
                settings.new_cards_per_day,
                settings.desired_retention,
                now.to_rfc3339(),
            ],
        )?;

        Ok(Deck {
            id,
            name: name.to_string(),
            settings,
            created_at: now,
        })
    }

    /// Get all decks
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_all_decks(&self) -> DbResult<Vec<Deck>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, name, new_cards_per_day, desired_retention, created_at
             FROM decks
             ORDER BY name",
        )?;

        let decks = stmt
            .query_map([], |row| {
                let id_str: String = row.get(0)?;
                let created_str: String = row.get(4)?;

                Ok(Deck {
                    id: Uuid::parse_str(&id_str).unwrap_or_default(),
                    name: row.get(1)?,
                    settings: DeckSettings {
                        new_cards_per_day: row.get(2)?,
                        desired_retention: row.get(3)?,
                    },
                    created_at: DateTime::parse_from_rfc3339(&created_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(decks)
    }

    /// Get a deck by ID
    ///
    /// # Errors
    /// Returns error if query fails or deck not found
    pub fn get_deck(&self, id: DeckId) -> DbResult<Deck> {
        let mut stmt = self.conn().prepare(
            "SELECT id, name, new_cards_per_day, desired_retention, created_at
             FROM decks
             WHERE id = ?1",
        )?;

        stmt.query_row([id.to_string()], |row| {
            let id_str: String = row.get(0)?;
            let created_str: String = row.get(4)?;

            Ok(Deck {
                id: Uuid::parse_str(&id_str).unwrap_or_default(),
                name: row.get(1)?,
                settings: DeckSettings {
                    new_cards_per_day: row.get(2)?,
                    desired_retention: row.get(3)?,
                },
                created_at: DateTime::parse_from_rfc3339(&created_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
            })
        })
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => DbError::NotFound {
                entity: "Deck".to_string(),
                id: id.to_string(),
            },
            other => DbError::Sqlite(other),
        })
    }

    /// Update deck settings
    ///
    /// # Errors
    /// Returns error if update fails
    pub fn update_deck_settings(&self, id: DeckId, settings: &DeckSettings) -> DbResult<()> {
        let rows = self.conn().execute(
            "UPDATE decks SET new_cards_per_day = ?1, desired_retention = ?2 WHERE id = ?3",
            params![
                settings.new_cards_per_day,
                settings.desired_retention,
                id.to_string()
            ],
        )?;

        if rows == 0 {
            return Err(DbError::NotFound {
                entity: "Deck".to_string(),
                id: id.to_string(),
            });
        }

        Ok(())
    }

    /// Update deck name
    ///
    /// # Errors
    /// Returns error if update fails
    pub fn update_deck_name(&self, id: DeckId, name: &str) -> DbResult<()> {
        let rows = self.conn().execute(
            "UPDATE decks SET name = ?1 WHERE id = ?2",
            params![name, id.to_string()],
        )?;

        if rows == 0 {
            return Err(DbError::NotFound {
                entity: "Deck".to_string(),
                id: id.to_string(),
            });
        }

        Ok(())
    }

    /// Delete a deck (cascades to cards)
    ///
    /// # Errors
    /// Returns error if delete fails
    pub fn delete_deck(&self, id: DeckId) -> DbResult<()> {
        let rows = self
            .conn()
            .execute("DELETE FROM decks WHERE id = ?1", [id.to_string()])?;

        if rows == 0 {
            return Err(DbError::NotFound {
                entity: "Deck".to_string(),
                id: id.to_string(),
            });
        }

        Ok(())
    }

    /// Get card counts for a deck
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_deck_card_counts(&self, id: DeckId) -> DbResult<DeckCardCounts> {
        let mut stmt = self.conn().prepare(
            "SELECT
                COUNT(*) as total,
                SUM(CASE WHEN state = 0 THEN 1 ELSE 0 END) as new,
                SUM(CASE WHEN state = 1 THEN 1 ELSE 0 END) as learning,
                SUM(CASE WHEN state = 2 THEN 1 ELSE 0 END) as review,
                SUM(CASE WHEN state = 3 THEN 1 ELSE 0 END) as relearning,
                SUM(CASE WHEN scheduled_days > 21 THEN 1 ELSE 0 END) as mature
             FROM cards c
             JOIN notes n ON c.note_id = n.id
             WHERE n.deck_id = ?1",
        )?;

        stmt.query_row([id.to_string()], |row| {
            Ok(DeckCardCounts {
                total: row.get(0)?,
                new: row.get(1)?,
                learning: row.get(2)?,
                review: row.get(3)?,
                relearning: row.get(4)?,
                mature: row.get(5)?,
            })
        })
        .map_err(DbError::Sqlite)
    }
}

/// Card counts for a deck
#[derive(Debug, Clone, Default)]
pub struct DeckCardCounts {
    pub total: u32,
    pub new: u32,
    pub learning: u32,
    pub review: u32,
    pub relearning: u32,
    pub mature: u32,
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_db() -> Database {
        Database::open_in_memory().expect("failed to create test database")
    }

    #[test]
    fn create_and_get_deck() {
        let db = setup_db();

        let deck = db.create_deck("Spanish").unwrap();
        assert_eq!(deck.name, "Spanish");
        assert_eq!(deck.settings.new_cards_per_day, 20);

        let retrieved = db.get_deck(deck.id).unwrap();
        assert_eq!(retrieved.name, "Spanish");
        assert_eq!(retrieved.id, deck.id);
    }

    #[test]
    fn get_all_decks() {
        let db = setup_db();

        db.create_deck("Spanish").unwrap();
        db.create_deck("French").unwrap();
        db.create_deck("German").unwrap();

        let decks = db.get_all_decks().unwrap();
        assert_eq!(decks.len(), 3);

        // Should be sorted by name
        assert_eq!(decks[0].name, "French");
        assert_eq!(decks[1].name, "German");
        assert_eq!(decks[2].name, "Spanish");
    }

    #[test]
    fn update_deck_settings() {
        let db = setup_db();

        let deck = db.create_deck("Spanish").unwrap();

        let new_settings = DeckSettings {
            new_cards_per_day: 30,
            desired_retention: 0.85,
        };
        db.update_deck_settings(deck.id, &new_settings).unwrap();

        let updated = db.get_deck(deck.id).unwrap();
        assert_eq!(updated.settings.new_cards_per_day, 30);
        assert!((updated.settings.desired_retention - 0.85).abs() < 0.001);
    }

    #[test]
    fn delete_deck() {
        let db = setup_db();

        let deck = db.create_deck("Spanish").unwrap();
        assert!(db.get_deck(deck.id).is_ok());

        db.delete_deck(deck.id).unwrap();
        assert!(db.get_deck(deck.id).is_err());
    }

    #[test]
    fn delete_nonexistent_deck() {
        let db = setup_db();

        let fake_id = Uuid::new_v4();
        let result = db.delete_deck(fake_id);

        assert!(matches!(result, Err(DbError::NotFound { .. })));
    }
}
