//! Anki collection.anki2 database parser
//!
//! Parses the SQLite database from an Anki .apkg file.

use crate::domain::NoteType;
use crate::import::ImportError;
use rusqlite::Connection;
use std::collections::HashMap;

/// Anki note field separator (Unit Separator character)
const FIELD_SEPARATOR: char = '\x1f';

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

/// Parse models from the Anki `col.models` JSON
///
/// # Errors
/// Returns error if JSON is invalid
pub fn parse_models(json: &str) -> Result<HashMap<i64, AnkiModel>, ImportError> {
    let models: HashMap<String, serde_json::Value> = serde_json::from_str(json)?;
    let mut result = HashMap::new();

    for (id_str, model_obj) in models {
        let id: i64 = id_str
            .parse()
            .map_err(|_| ImportError::Corrupt("Invalid model ID".to_string()))?;

        let name = model_obj
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or("Unknown")
            .to_string();

        // Extract field names from flds array
        let field_names: Vec<String> = model_obj
            .get("flds")
            .and_then(|f| f.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|f| f.get("name").and_then(|n| n.as_str()))
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();

        // Detect model type from name and template count
        let template_count = model_obj
            .get("tmpls")
            .and_then(|t| t.as_array())
            .map(Vec::len)
            .unwrap_or(1);

        let model_type = detect_model_type_with_templates(&name, template_count);

        result.insert(
            id,
            AnkiModel {
                id,
                name,
                model_type,
                field_names,
            },
        );
    }

    Ok(result)
}

/// Parse notes from the Anki SQLite database
///
/// # Errors
/// Returns error if database query fails
pub fn parse_notes(conn: &Connection) -> Result<Vec<AnkiNote>, ImportError> {
    let mut stmt = conn.prepare("SELECT id, mid, flds, tags FROM notes")?;

    let notes = stmt
        .query_map([], |row| {
            let id: i64 = row.get(0)?;
            let model_id: i64 = row.get(1)?;
            let flds: String = row.get(2)?;
            let tags_str: String = row.get(3)?;

            // Split fields by Unit Separator
            let fields: Vec<String> = flds.split(FIELD_SEPARATOR).map(String::from).collect();

            // Split tags by space
            let tags: Vec<String> = tags_str.split_whitespace().map(String::from).collect();

            Ok(AnkiNote {
                id,
                model_id,
                fields,
                tags,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(notes)
}

/// Convert an Anki note to our NoteType
///
/// # Returns
/// None if note type is not supported or fields are missing
#[must_use]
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

/// Detect model type from Anki model name and template count
/// If a model has 2 templates and isn't explicitly cloze, it's likely reversed
#[must_use]
fn detect_model_type_with_templates(name: &str, template_count: usize) -> AnkiModelType {
    let lower = name.to_lowercase();

    if lower.contains("cloze") {
        AnkiModelType::Cloze
    } else if lower.contains("reversed") || lower.contains("both ways") || template_count >= 2 {
        // Models with 2+ templates typically generate forward and reverse cards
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
    fn detect_reversed_by_template_count() {
        // A model with 2 templates should be detected as reversed
        assert_eq!(
            detect_model_type_with_templates("Custom Model", 2),
            AnkiModelType::BasicReversed
        );
        // A model with 1 template and no keywords should be unknown
        assert_eq!(
            detect_model_type_with_templates("Custom Model", 1),
            AnkiModelType::Unknown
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

    #[test]
    fn convert_reversed_note() {
        let note = AnkiNote {
            id: 1,
            model_id: 1,
            fields: vec!["word".to_string(), "translation".to_string()],
            tags: vec![],
        };
        let model = AnkiModel {
            id: 1,
            name: "Basic (and reversed card)".to_string(),
            model_type: AnkiModelType::BasicReversed,
            field_names: vec!["Front".to_string(), "Back".to_string()],
        };

        let result = convert_anki_note(&note, &model).unwrap();
        match result {
            NoteType::Basic {
                front,
                back,
                reversed,
            } => {
                assert_eq!(front, "word");
                assert_eq!(back, "translation");
                assert!(reversed);
            }
            _ => panic!("Expected Basic reversed note type"),
        }
    }

    #[test]
    fn parse_models_json() {
        let json = r#"{
            "1234567890": {
                "name": "Basic",
                "flds": [
                    {"name": "Front", "ord": 0},
                    {"name": "Back", "ord": 1}
                ],
                "tmpls": [{"name": "Card 1"}]
            }
        }"#;

        let models = parse_models(json).unwrap();
        assert_eq!(models.len(), 1);

        let model = models.get(&1234567890).unwrap();
        assert_eq!(model.name, "Basic");
        assert_eq!(model.field_names, vec!["Front", "Back"]);
        assert_eq!(model.model_type, AnkiModelType::Basic);
    }

    #[test]
    fn parse_fields_with_separator() {
        let fields = "front\x1fback\x1fextra";
        let parts: Vec<&str> = fields.split(FIELD_SEPARATOR).collect();
        assert_eq!(parts, vec!["front", "back", "extra"]);
    }
}
