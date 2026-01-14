//! recall-cli - Command line interface for Recall flashcard app
//!
//! Primarily intended for batch card creation via Claude Code or scripts.

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use recall_lib::db::Database;
use recall_lib::domain::{create_cards_from_note, NoteType};
use serde::Deserialize;
use std::io::{self, Read};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "recall-cli")]
#[command(version, about = "CLI for Recall flashcard app")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Import cards from JSON file (use "-" for stdin)
    Import {
        /// Path to JSON file, or "-" to read from stdin
        file: PathBuf,
    },
    /// List all decks
    ListDecks,
    /// Create a new deck
    CreateDeck {
        /// Name of the deck to create
        name: String,
    },
}

/// JSON input format for importing cards
#[derive(Deserialize)]
struct ImportData {
    /// Name of the deck (will be created if it doesn't exist)
    deck: String,
    /// Cards to import
    cards: Vec<CardInput>,
}

/// A card to import
#[derive(Deserialize)]
#[serde(tag = "type")]
enum CardInput {
    /// Basic front/back card
    #[serde(rename = "basic")]
    Basic {
        front: String,
        back: String,
        #[serde(default)]
        reversed: bool,
    },
    /// Cloze deletion card
    #[serde(rename = "cloze")]
    Cloze {
        /// Text with {{c1::...}} markers
        text: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let db = Database::open_default().context("Failed to open database")?;

    match cli.command {
        Commands::Import { file } => import_cards(&db, &file)?,
        Commands::ListDecks => list_decks(&db)?,
        Commands::CreateDeck { name } => create_deck(&db, &name)?,
    }

    Ok(())
}

fn import_cards(db: &Database, file: &PathBuf) -> Result<()> {
    // Read JSON from file or stdin
    let json = if file.as_os_str() == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .context("Failed to read from stdin")?;
        buf
    } else {
        std::fs::read_to_string(file)
            .with_context(|| format!("Failed to read file: {}", file.display()))?
    };

    let data: ImportData = serde_json::from_str(&json).context("Failed to parse JSON")?;

    // Find or create deck
    let deck = match find_deck_by_name(db, &data.deck)? {
        Some(deck) => deck,
        None => {
            let deck = db
                .create_deck(&data.deck)
                .context("Failed to create deck")?;
            eprintln!("Created deck: {}", data.deck);
            deck
        }
    };

    // Import cards
    let mut cards_created = 0;
    let mut notes_created = 0;

    for card_input in data.cards {
        let note_type = match card_input {
            CardInput::Basic {
                front,
                back,
                reversed,
            } => NoteType::Basic {
                front,
                back,
                reversed,
            },
            CardInput::Cloze { text } => NoteType::Cloze { text },
        };

        // Create note
        let note = db
            .create_note(deck.id, note_type)
            .context("Failed to create note")?;
        notes_created += 1;

        // Create cards from note
        let cards = create_cards_from_note(&note);
        for card in &cards {
            db.create_card(card).context("Failed to create card")?;
            cards_created += 1;
        }
    }

    println!(
        "Imported {} notes ({} cards) into deck \"{}\"",
        notes_created, cards_created, data.deck
    );

    Ok(())
}

fn list_decks(db: &Database) -> Result<()> {
    let decks = db.get_all_decks().context("Failed to get decks")?;

    if decks.is_empty() {
        println!("No decks found.");
        return Ok(());
    }

    println!("{:<36}  {:<20}  {:>8}", "ID", "Name", "Cards");
    println!("{}", "-".repeat(68));

    for deck in decks {
        let counts = db.get_deck_card_counts(deck.id).unwrap_or_default();
        println!("{:<36}  {:<20}  {:>8}", deck.id, deck.name, counts.total);
    }

    Ok(())
}

fn create_deck(db: &Database, name: &str) -> Result<()> {
    // Check if deck already exists
    if find_deck_by_name(db, name)?.is_some() {
        println!("Deck \"{}\" already exists.", name);
        return Ok(());
    }

    let deck = db.create_deck(name).context("Failed to create deck")?;
    println!("Created deck \"{}\" (id: {})", deck.name, deck.id);

    Ok(())
}

fn find_deck_by_name(db: &Database, name: &str) -> Result<Option<recall_lib::domain::Deck>> {
    let decks = db.get_all_decks().context("Failed to get decks")?;
    Ok(decks.into_iter().find(|d| d.name == name))
}
