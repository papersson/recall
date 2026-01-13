//! Input validation and card quality warnings
//!
//! Per SPEC Section 5 (validation) and S1 (quality warnings)

use super::types::NoteType;
use thiserror::Error;

/// Maximum content length per SPEC
pub const MAX_CONTENT_LENGTH: usize = 10_000;

/// Maximum deck name length per SPEC
pub const MAX_DECK_NAME_LENGTH: usize = 100;

/// Word count threshold for prose warning
const PROSE_WORD_THRESHOLD: usize = 50;

/// Validation error for invalid input
#[derive(Debug, Error)]
pub enum ValidationError {
    #[error("Front of card cannot be empty")]
    EmptyFront,

    #[error("Back of card cannot be empty")]
    EmptyBack,

    #[error("Content exceeds {MAX_CONTENT_LENGTH} character limit")]
    ContentTooLong,

    #[error("Cloze note must contain at least one {{{{c1::...}}}} deletion")]
    NoClozeMarkers,

    #[error("Deck name cannot be empty")]
    EmptyDeckName,

    #[error("Deck name exceeds {MAX_DECK_NAME_LENGTH} character limit")]
    DeckNameTooLong,

    #[error("Invalid retention value: must be between 0.70 and 0.97")]
    InvalidRetention,

    #[error("Invalid new cards per day: must be between 0 and 9999")]
    InvalidNewCardsLimit,
}

/// Non-blocking quality warning (per SPEC S1)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QualityWarning {
    /// Card has multiple concepts (commas/bullets in answer)
    MultipleConcepts,
    /// Missing context (single word with multiple translations)
    MissingContext,
    /// Long prose explanation (>50 words in answer)
    ProseExplanation,
}

impl QualityWarning {
    /// Get user-friendly warning message
    #[must_use]
    pub fn message(&self) -> &'static str {
        match self {
            Self::MultipleConcepts => {
                "This card has multiple items. Consider splitting into separate cards."
            }
            Self::MissingContext => {
                "This word has multiple meanings. Consider adding a sentence for context."
            }
            Self::ProseExplanation => {
                "Long answers are harder to review. Consider breaking into specific examples."
            }
        }
    }
}

/// Validate a note and return any errors
pub fn validate_note(note_type: &NoteType) -> Result<(), ValidationError> {
    match note_type {
        NoteType::Basic { front, back, .. } => {
            if front.trim().is_empty() {
                return Err(ValidationError::EmptyFront);
            }
            if back.trim().is_empty() {
                return Err(ValidationError::EmptyBack);
            }
            if front.len() > MAX_CONTENT_LENGTH || back.len() > MAX_CONTENT_LENGTH {
                return Err(ValidationError::ContentTooLong);
            }
        }
        NoteType::Cloze { text } => {
            if text.len() > MAX_CONTENT_LENGTH {
                return Err(ValidationError::ContentTooLong);
            }
            // Check for at least one cloze marker
            if !text.contains("{{c") || !text.contains("::") {
                return Err(ValidationError::NoClozeMarkers);
            }
        }
    }
    Ok(())
}

/// Check for quality warnings (non-blocking)
#[must_use]
pub fn check_quality_warnings(note_type: &NoteType) -> Vec<QualityWarning> {
    let mut warnings = Vec::new();

    match note_type {
        NoteType::Basic { front, back, .. } => {
            // Check for multiple concepts (commas, bullets, semicolons in answer)
            if has_multiple_concepts(back) {
                warnings.push(QualityWarning::MultipleConcepts);
            }

            // Check for missing context (single word front with comma in back)
            if is_single_word(front) && back.contains(',') {
                warnings.push(QualityWarning::MissingContext);
            }

            // Check for prose explanation
            if word_count(back) > PROSE_WORD_THRESHOLD {
                warnings.push(QualityWarning::ProseExplanation);
            }
        }
        NoteType::Cloze { text } => {
            // Cloze cards inherently have context, so fewer warnings apply
            if word_count(text) > PROSE_WORD_THRESHOLD * 2 {
                warnings.push(QualityWarning::ProseExplanation);
            }
        }
    }

    warnings
}

/// Validate deck name
pub fn validate_deck_name(name: &str) -> Result<(), ValidationError> {
    if name.trim().is_empty() {
        return Err(ValidationError::EmptyDeckName);
    }
    if name.len() > MAX_DECK_NAME_LENGTH {
        return Err(ValidationError::DeckNameTooLong);
    }
    Ok(())
}

/// Validate desired retention (0.70 to 0.97)
pub fn validate_retention(retention: f32) -> Result<(), ValidationError> {
    if !(0.70..=0.97).contains(&retention) {
        return Err(ValidationError::InvalidRetention);
    }
    Ok(())
}

/// Validate new cards per day limit (0 to 9999)
pub fn validate_new_cards_limit(limit: u16) -> Result<(), ValidationError> {
    if limit > 9999 {
        return Err(ValidationError::InvalidNewCardsLimit);
    }
    Ok(())
}

// ============================================================================
// Helper functions
// ============================================================================

fn has_multiple_concepts(text: &str) -> bool {
    // Check for list indicators
    text.contains(", ") || text.contains("; ") || text.contains(" - ") || text.contains("\n-")
}

fn is_single_word(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && !trimmed.contains(char::is_whitespace)
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_basic_note_success() {
        let note = NoteType::Basic {
            front: "perro".to_string(),
            back: "dog".to_string(),
            reversed: false,
        };
        assert!(validate_note(&note).is_ok());
    }

    #[test]
    fn validate_basic_note_empty_front() {
        let note = NoteType::Basic {
            front: "  ".to_string(),
            back: "dog".to_string(),
            reversed: false,
        };
        assert!(matches!(
            validate_note(&note),
            Err(ValidationError::EmptyFront)
        ));
    }

    #[test]
    fn validate_cloze_note_success() {
        let note = NoteType::Cloze {
            text: "El {{c1::perro}} es grande".to_string(),
        };
        assert!(validate_note(&note).is_ok());
    }

    #[test]
    fn validate_cloze_note_no_markers() {
        let note = NoteType::Cloze {
            text: "El perro es grande".to_string(),
        };
        assert!(matches!(
            validate_note(&note),
            Err(ValidationError::NoClozeMarkers)
        ));
    }

    #[test]
    fn quality_warning_multiple_concepts() {
        let note = NoteType::Basic {
            front: "perro, gato, pájaro".to_string(),
            back: "dog, cat, bird".to_string(),
            reversed: false,
        };
        let warnings = check_quality_warnings(&note);
        assert!(warnings.contains(&QualityWarning::MultipleConcepts));
    }

    #[test]
    fn quality_warning_missing_context() {
        let note = NoteType::Basic {
            front: "hacer".to_string(),
            back: "to do, to make".to_string(),
            reversed: false,
        };
        let warnings = check_quality_warnings(&note);
        assert!(warnings.contains(&QualityWarning::MissingContext));
    }

    #[test]
    fn quality_warning_prose() {
        let long_text = "word ".repeat(60);
        let note = NoteType::Basic {
            front: "question".to_string(),
            back: long_text,
            reversed: false,
        };
        let warnings = check_quality_warnings(&note);
        assert!(warnings.contains(&QualityWarning::ProseExplanation));
    }

    #[test]
    fn validate_deck_name_success() {
        assert!(validate_deck_name("Spanish").is_ok());
        assert!(validate_deck_name("My Deck 123").is_ok());
    }

    #[test]
    fn validate_deck_name_empty() {
        assert!(matches!(
            validate_deck_name(""),
            Err(ValidationError::EmptyDeckName)
        ));
    }

    #[test]
    fn validate_retention_range() {
        assert!(validate_retention(0.90).is_ok());
        assert!(validate_retention(0.70).is_ok());
        assert!(validate_retention(0.97).is_ok());
        assert!(validate_retention(0.69).is_err());
        assert!(validate_retention(0.98).is_err());
    }
}
