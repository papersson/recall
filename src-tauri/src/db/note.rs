//! Note database operations

use super::schema::{Database, DbError, DbResult};
use crate::domain::{DeckId, Note, NoteId, NoteType};
use chrono::{DateTime, Utc};
use rusqlite::params;
use uuid::Uuid;

impl Database {
    /// Create a new note
    ///
    /// # Errors
    /// Returns error if note cannot be created
    pub fn create_note(&self, deck_id: DeckId, note_type: NoteType) -> DbResult<Note> {
        let id = Uuid::new_v4();
        let now = Utc::now();

        match &note_type {
            NoteType::Basic {
                front,
                back,
                reversed,
            } => {
                self.conn().execute(
                    "INSERT INTO notes (id, deck_id, note_type, front, back, reversed, created_at, updated_at)
                     VALUES (?1, ?2, 'basic', ?3, ?4, ?5, ?6, ?7)",
                    params![
                        id.to_string(),
                        deck_id.to_string(),
                        front,
                        back,
                        *reversed as i32,
                        now.to_rfc3339(),
                        now.to_rfc3339(),
                    ],
                )?;
            }
            NoteType::Cloze { text } => {
                self.conn().execute(
                    "INSERT INTO notes (id, deck_id, note_type, cloze_text, created_at, updated_at)
                     VALUES (?1, ?2, 'cloze', ?3, ?4, ?5)",
                    params![
                        id.to_string(),
                        deck_id.to_string(),
                        text,
                        now.to_rfc3339(),
                        now.to_rfc3339(),
                    ],
                )?;
            }
        }

        Ok(Note {
            id,
            deck_id,
            note_type,
            created_at: now,
            updated_at: now,
        })
    }

    /// Get a note by ID
    ///
    /// # Errors
    /// Returns error if query fails or note not found
    pub fn get_note(&self, id: NoteId) -> DbResult<Note> {
        let mut stmt = self.conn().prepare(
            "SELECT id, deck_id, note_type, front, back, reversed, cloze_text, created_at, updated_at
             FROM notes
             WHERE id = ?1",
        )?;

        stmt.query_row([id.to_string()], |row| {
            let id_str: String = row.get(0)?;
            let deck_id_str: String = row.get(1)?;
            let note_type_str: String = row.get(2)?;
            let created_str: String = row.get(7)?;
            let updated_str: String = row.get(8)?;

            let note_type = if note_type_str == "basic" {
                NoteType::Basic {
                    front: row.get(3)?,
                    back: row.get(4)?,
                    reversed: row.get::<_, i32>(5)? != 0,
                }
            } else {
                NoteType::Cloze { text: row.get(6)? }
            };

            Ok(Note {
                id: Uuid::parse_str(&id_str).unwrap_or_default(),
                deck_id: Uuid::parse_str(&deck_id_str).unwrap_or_default(),
                note_type,
                created_at: DateTime::parse_from_rfc3339(&created_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                updated_at: DateTime::parse_from_rfc3339(&updated_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
            })
        })
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => DbError::NotFound {
                entity: "Note".to_string(),
                id: id.to_string(),
            },
            other => DbError::Sqlite(other),
        })
    }

    /// Get all notes for a deck
    ///
    /// # Errors
    /// Returns error if query fails
    pub fn get_notes_for_deck(&self, deck_id: DeckId) -> DbResult<Vec<Note>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, deck_id, note_type, front, back, reversed, cloze_text, created_at, updated_at
             FROM notes
             WHERE deck_id = ?1
             ORDER BY created_at DESC",
        )?;

        let notes = stmt
            .query_map([deck_id.to_string()], |row| {
                let id_str: String = row.get(0)?;
                let deck_id_str: String = row.get(1)?;
                let note_type_str: String = row.get(2)?;
                let created_str: String = row.get(7)?;
                let updated_str: String = row.get(8)?;

                let note_type = if note_type_str == "basic" {
                    NoteType::Basic {
                        front: row.get(3)?,
                        back: row.get(4)?,
                        reversed: row.get::<_, i32>(5)? != 0,
                    }
                } else {
                    NoteType::Cloze { text: row.get(6)? }
                };

                Ok(Note {
                    id: Uuid::parse_str(&id_str).unwrap_or_default(),
                    deck_id: Uuid::parse_str(&deck_id_str).unwrap_or_default(),
                    note_type,
                    created_at: DateTime::parse_from_rfc3339(&created_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    updated_at: DateTime::parse_from_rfc3339(&updated_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(notes)
    }

    /// Update a note
    ///
    /// # Errors
    /// Returns error if update fails
    pub fn update_note(&self, id: NoteId, note_type: &NoteType) -> DbResult<()> {
        let now = Utc::now();

        let rows = match note_type {
            NoteType::Basic {
                front,
                back,
                reversed,
            } => self.conn().execute(
                "UPDATE notes SET front = ?1, back = ?2, reversed = ?3, updated_at = ?4 WHERE id = ?5",
                params![front, back, *reversed as i32, now.to_rfc3339(), id.to_string()],
            )?,
            NoteType::Cloze { text } => self.conn().execute(
                "UPDATE notes SET cloze_text = ?1, updated_at = ?2 WHERE id = ?3",
                params![text, now.to_rfc3339(), id.to_string()],
            )?,
        };

        if rows == 0 {
            return Err(DbError::NotFound {
                entity: "Note".to_string(),
                id: id.to_string(),
            });
        }

        Ok(())
    }

    /// Delete a note (cascades to cards)
    ///
    /// # Errors
    /// Returns error if delete fails
    pub fn delete_note(&self, id: NoteId) -> DbResult<()> {
        let rows = self
            .conn()
            .execute("DELETE FROM notes WHERE id = ?1", [id.to_string()])?;

        if rows == 0 {
            return Err(DbError::NotFound {
                entity: "Note".to_string(),
                id: id.to_string(),
            });
        }

        Ok(())
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_db() -> (Database, DeckId) {
        let db = Database::open_in_memory().expect("failed to create test database");
        let deck = db.create_deck("Test").unwrap();
        (db, deck.id)
    }

    #[test]
    fn create_and_get_basic_note() {
        let (db, deck_id) = setup_db();

        let note = db
            .create_note(
                deck_id,
                NoteType::Basic {
                    front: "perro".to_string(),
                    back: "dog".to_string(),
                    reversed: false,
                },
            )
            .unwrap();

        let retrieved = db.get_note(note.id).unwrap();
        match &retrieved.note_type {
            NoteType::Basic {
                front,
                back,
                reversed,
            } => {
                assert_eq!(front, "perro");
                assert_eq!(back, "dog");
                assert!(!reversed);
            }
            _ => panic!("Expected Basic note type"),
        }
    }

    #[test]
    fn create_and_get_cloze_note() {
        let (db, deck_id) = setup_db();

        let note = db
            .create_note(
                deck_id,
                NoteType::Cloze {
                    text: "El {{c1::perro}} es {{c2::grande}}".to_string(),
                },
            )
            .unwrap();

        let retrieved = db.get_note(note.id).unwrap();
        match &retrieved.note_type {
            NoteType::Cloze { text } => {
                assert_eq!(text, "El {{c1::perro}} es {{c2::grande}}");
            }
            _ => panic!("Expected Cloze note type"),
        }
    }

    #[test]
    fn get_notes_for_deck() {
        let (db, deck_id) = setup_db();

        db.create_note(
            deck_id,
            NoteType::Basic {
                front: "one".to_string(),
                back: "uno".to_string(),
                reversed: false,
            },
        )
        .unwrap();

        db.create_note(
            deck_id,
            NoteType::Basic {
                front: "two".to_string(),
                back: "dos".to_string(),
                reversed: false,
            },
        )
        .unwrap();

        let notes = db.get_notes_for_deck(deck_id).unwrap();
        assert_eq!(notes.len(), 2);
    }

    #[test]
    fn delete_note() {
        let (db, deck_id) = setup_db();

        let note = db
            .create_note(
                deck_id,
                NoteType::Basic {
                    front: "perro".to_string(),
                    back: "dog".to_string(),
                    reversed: false,
                },
            )
            .unwrap();

        db.delete_note(note.id).unwrap();
        assert!(db.get_note(note.id).is_err());
    }
}
