//! Card generation from notes

use super::types::{Card, Note, NoteType, SchedulingState};
use regex::Regex;
use std::sync::LazyLock;
use uuid::Uuid;

/// Cloze pattern: `{{cN::answer}}` or `{{cN::answer::hint}}`
static CLOZE_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{c(\d+)::([^}]+?)(?:::([^}]+))?\}\}").unwrap());

/// Parsed cloze deletion
#[derive(Debug, Clone, PartialEq)]
pub struct ClozeDeletion {
    /// The cloze index (1, 2, 3, ...)
    pub index: u8,
    /// The hidden answer
    pub answer: String,
    /// Optional hint shown in brackets
    pub hint: Option<String>,
    /// Start position in original text
    pub start: usize,
    /// End position in original text
    pub end: usize,
}

/// Parse cloze deletions from text
///
/// # Example
/// ```ignore
/// let text = "El {{c1::perro}} es {{c2::grande}}";
/// let clozes = parse_cloze(text);
/// assert_eq!(clozes.len(), 2);
/// ```
#[must_use]
pub fn parse_cloze(text: &str) -> Vec<ClozeDeletion> {
    CLOZE_PATTERN
        .captures_iter(text)
        .filter_map(|cap| {
            let index: u8 = cap.get(1)?.as_str().parse().ok()?;
            let answer = cap.get(2)?.as_str().to_string();
            let hint = cap.get(3).map(|m| m.as_str().to_string());
            let m = cap.get(0)?;

            Some(ClozeDeletion {
                index,
                answer,
                hint,
                start: m.start(),
                end: m.end(),
            })
        })
        .collect()
}

/// Get unique cloze indices from text
#[must_use]
pub fn get_cloze_indices(text: &str) -> Vec<u8> {
    let clozes = parse_cloze(text);
    let mut indices: Vec<u8> = clozes.iter().map(|c| c.index).collect();
    indices.sort_unstable();
    indices.dedup();
    indices
}

/// Generate the front side for a cloze card
///
/// For the target index, shows `[...]` or `[hint]`
/// For other indices, shows the revealed answer
#[must_use]
pub fn generate_cloze_front(text: &str, target_index: u8) -> String {
    let mut result = String::with_capacity(text.len());
    let mut last_end = 0;

    for cloze in parse_cloze(text) {
        // Add text before this cloze
        result.push_str(&text[last_end..cloze.start]);

        if cloze.index == target_index {
            // This is the target - show as blank or hint
            match &cloze.hint {
                Some(hint) => result.push_str(&format!("[{hint}]")),
                None => result.push_str("[...]"),
            }
        } else {
            // Not the target - show the answer
            result.push_str(&cloze.answer);
        }

        last_end = cloze.end;
    }

    // Add remaining text
    result.push_str(&text[last_end..]);
    result
}

/// Generate the back side for a cloze card (the answer)
#[must_use]
pub fn generate_cloze_back(text: &str, target_index: u8) -> String {
    parse_cloze(text)
        .into_iter()
        .find(|c| c.index == target_index)
        .map_or_else(String::new, |c| c.answer)
}

/// Generate cards from a note
///
/// - Basic note: 1 card (or 2 if reversed)
/// - Cloze note: 1 card per unique cloze index
#[must_use]
pub fn create_cards_from_note(note: &Note) -> Vec<Card> {
    match &note.note_type {
        NoteType::Basic { reversed, .. } => {
            let mut cards = vec![Card {
                id: Uuid::new_v4(),
                note_id: note.id,
                card_ordinal: 0,
                scheduling: SchedulingState::default(),
            }];

            if *reversed {
                cards.push(Card {
                    id: Uuid::new_v4(),
                    note_id: note.id,
                    card_ordinal: 1,
                    scheduling: SchedulingState::default(),
                });
            }

            cards
        }
        NoteType::Cloze { text } => {
            let indices = get_cloze_indices(text);
            indices
                .into_iter()
                .map(|idx| Card {
                    id: Uuid::new_v4(),
                    note_id: note.id,
                    card_ordinal: idx,
                    scheduling: SchedulingState::default(),
                })
                .collect()
        }
    }
}

/// Render the front of a card for display
#[must_use]
pub fn render_card_front(note: &Note, card: &Card) -> String {
    let content = match &note.note_type {
        NoteType::Basic { front, back, .. } => {
            if card.card_ordinal == 0 {
                front.clone()
            } else {
                // Reversed card
                back.clone()
            }
        }
        NoteType::Cloze { text } => generate_cloze_front(text, card.card_ordinal),
    };
    rewrite_media_paths(&content)
}

/// Render the back of a card for display
#[must_use]
pub fn render_card_back(note: &Note, card: &Card) -> String {
    let content = match &note.note_type {
        NoteType::Basic { front, back, .. } => {
            if card.card_ordinal == 0 {
                back.clone()
            } else {
                // Reversed card
                front.clone()
            }
        }
        NoteType::Cloze { text } => generate_cloze_back(text, card.card_ordinal),
    };
    rewrite_media_paths(&content)
}

/// Rewrite media paths to use Tauri asset protocol
fn rewrite_media_paths(content: &str) -> String {
    // Get media directory
    let media_dir = match crate::db::Database::default_data_dir() {
        Some(dir) => dir.join("media"),
        None => return content.to_string(),
    };

    let media_path = media_dir.to_string_lossy();

    // Rewrite <img src="filename"> to <img src="asset://localhost/{path}/filename">
    let re = regex::Regex::new(r#"<img\s+src="([^"]+)""#).unwrap();
    let result = re.replace_all(content, |caps: &regex::Captures| {
        let filename = &caps[1];
        // Skip if already a URL or absolute path
        if filename.starts_with("http")
            || filename.starts_with("asset://")
            || filename.starts_with('/')
        {
            return caps[0].to_string();
        }
        format!(r#"<img src="asset://localhost/{media_path}/{filename}""#)
    });

    result.to_string()
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn parse_cloze_basic() {
        let text = "El {{c1::perro}} es {{c2::grande}}";
        let clozes = parse_cloze(text);

        assert_eq!(clozes.len(), 2);
        assert_eq!(clozes[0].index, 1);
        assert_eq!(clozes[0].answer, "perro");
        assert_eq!(clozes[1].index, 2);
        assert_eq!(clozes[1].answer, "grande");
    }

    #[test]
    fn parse_cloze_with_hint() {
        let text = "{{c1::answer::hint}}";
        let clozes = parse_cloze(text);

        assert_eq!(clozes.len(), 1);
        assert_eq!(clozes[0].answer, "answer");
        assert_eq!(clozes[0].hint, Some("hint".to_string()));
    }

    #[test]
    fn cloze_front_generation() {
        let text = "El {{c1::perro}} es {{c2::grande}}";

        let front1 = generate_cloze_front(text, 1);
        assert_eq!(front1, "El [...] es grande");

        let front2 = generate_cloze_front(text, 2);
        assert_eq!(front2, "El perro es [...]");
    }

    #[test]
    fn cloze_front_with_hint() {
        let text = "{{c1::perro::animal}}";
        let front = generate_cloze_front(text, 1);
        assert_eq!(front, "[animal]");
    }

    #[test]
    fn cloze_back_generation() {
        let text = "El {{c1::perro}} es {{c2::grande}}";

        assert_eq!(generate_cloze_back(text, 1), "perro");
        assert_eq!(generate_cloze_back(text, 2), "grande");
    }

    #[test]
    fn get_unique_cloze_indices() {
        let text = "{{c1::a}} {{c2::b}} {{c1::c}}";
        let indices = get_cloze_indices(text);
        assert_eq!(indices, vec![1, 2]);
    }

    #[test]
    fn create_basic_cards() {
        let note = Note {
            id: Uuid::new_v4(),
            deck_id: Uuid::new_v4(),
            note_type: NoteType::Basic {
                front: "perro".to_string(),
                back: "dog".to_string(),
                reversed: false,
            },
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let cards = create_cards_from_note(&note);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].card_ordinal, 0);
    }

    #[test]
    fn create_reversed_cards() {
        let note = Note {
            id: Uuid::new_v4(),
            deck_id: Uuid::new_v4(),
            note_type: NoteType::Basic {
                front: "el gato".to_string(),
                back: "the cat".to_string(),
                reversed: true,
            },
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let cards = create_cards_from_note(&note);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].card_ordinal, 0);
        assert_eq!(cards[1].card_ordinal, 1);
    }

    #[test]
    fn create_cloze_cards() {
        let note = Note {
            id: Uuid::new_v4(),
            deck_id: Uuid::new_v4(),
            note_type: NoteType::Cloze {
                text: "El {{c1::perro}} es {{c2::grande}}".to_string(),
            },
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let cards = create_cards_from_note(&note);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].card_ordinal, 1);
        assert_eq!(cards[1].card_ordinal, 2);
    }
}
