//! Anki collection.anki2 database parser
//!
//! Parses the SQLite database from an Anki .apkg file.

use crate::domain::NoteType;

/// Parsed Anki note
#[derive(Debug)]
pub struct AnkiNote {
    pub id: i64,
    pub model_id: i64,
    pub fields: Vec<String>,
    pub tags: Vec<String>,
}

/// Anki note model (template)
#[derive(Debug)]
pub struct AnkiModel {
    pub id: i64,
    pub name: String,
    pub model_type: AnkiModelType,
    pub field_names: Vec<String>,
}

/// Type of Anki note model
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnkiModelType {
    Basic,
    BasicReversed,
    Cloze,
    Unknown,
}

/// Convert an Anki note to our NoteType
///
/// # Errors
/// Returns None if note type is not supported
pub fn convert_anki_note(note: &AnkiNote, model: &AnkiModel) -> Option<NoteType> {
    match model.model_type {
        AnkiModelType::Basic => {
            let front = note.fields.first()?.clone();
            let back = note.fields.get(1)?.clone();
            Some(NoteType::Basic {
                front,
                back,
                reversed: false,
            })
        }
        AnkiModelType::BasicReversed => {
            let front = note.fields.first()?.clone();
            let back = note.fields.get(1)?.clone();
            Some(NoteType::Basic {
                front,
                back,
                reversed: true,
            })
        }
        AnkiModelType::Cloze => {
            let text = note.fields.first()?.clone();
            Some(NoteType::Cloze { text })
        }
        AnkiModelType::Unknown => {
            // Per SPEC S2: graceful degradation - use first field as front, second as back
            let front = note.fields.first()?.clone();
            let back = note.fields.get(1).cloned().unwrap_or_default();
            Some(NoteType::Basic {
                front,
                back,
                reversed: false,
            })
        }
    }
}

/// Detect model type from Anki model name
#[must_use]
pub fn detect_model_type(name: &str) -> AnkiModelType {
    let lower = name.to_lowercase();

    if lower.contains("cloze") {
        AnkiModelType::Cloze
    } else if lower.contains("reversed") || lower.contains("both ways") {
        AnkiModelType::BasicReversed
    } else if lower.contains("basic") {
        AnkiModelType::Basic
    } else {
        AnkiModelType::Unknown
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_basic_model() {
        assert_eq!(detect_model_type("Basic"), AnkiModelType::Basic);
        assert_eq!(detect_model_type("Basic-123"), AnkiModelType::Basic);
    }

    #[test]
    fn detect_cloze_model() {
        assert_eq!(detect_model_type("Cloze"), AnkiModelType::Cloze);
        assert_eq!(
            detect_model_type("Basic (and reversed card) + Cloze"),
            AnkiModelType::Cloze
        );
    }

    #[test]
    fn detect_reversed_model() {
        assert_eq!(
            detect_model_type("Basic (and reversed card)"),
            AnkiModelType::BasicReversed
        );
        assert_eq!(
            detect_model_type("Basic - both ways"),
            AnkiModelType::BasicReversed
        );
    }

    #[test]
    fn convert_basic_note() {
        let note = AnkiNote {
            id: 1,
            model_id: 1,
            fields: vec!["front".to_string(), "back".to_string()],
            tags: vec![],
        };
        let model = AnkiModel {
            id: 1,
            name: "Basic".to_string(),
            model_type: AnkiModelType::Basic,
            field_names: vec!["Front".to_string(), "Back".to_string()],
        };

        let result = convert_anki_note(&note, &model).unwrap();
        match result {
            NoteType::Basic {
                front,
                back,
                reversed,
            } => {
                assert_eq!(front, "front");
                assert_eq!(back, "back");
                assert!(!reversed);
            }
            _ => panic!("Expected Basic note type"),
        }
    }
}
