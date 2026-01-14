# Implementation Prompt: Recall

You are implementing **Recall**, a modern spaced repetition app. The complete specification is in `SPEC.md` in this directory. Read it thoroughly before writing any code.

---

## Current State (as of 2026-01-14)

**Completed:** Phases 1-5 (Foundation, Card System, Review Engine, Anki Import, Polish)
**App runs:** `cargo tauri dev` (requires `cargo install tauri-cli trunk --locked`)
**Tests pass:** `cargo test --workspace` (58 tests)
**Status:** MVP complete

### What Works:
- Create/list/delete decks
- Create basic and cloze cards with quality warnings
- Review cards with keyboard navigation (Space, 1/2/3, j/k/l)
- Time estimate display ("~X min")
- Session complete screen ("Done for today!")
- CLI for batch card creation (`recall-cli`)
- **Anki .apkg import** with media files (images display in review)
- Deck page pagination (shows first 100 cards)
- **Progress/stats page** with streak, card counts, retention rate, time invested
- **Theme toggle** (dark/light) with localStorage persistence

### CLI Usage:
```bash
# Build CLI
cargo build -p recall --bin recall-cli

# List decks
./target/debug/recall-cli list-decks

# Create deck
./target/debug/recall-cli create-deck "Spanish"

# Import cards from JSON (or stdin with "-")
./target/debug/recall-cli import cards.json

# JSON format:
{
  "deck": "Spanish",
  "cards": [
    {"type": "basic", "front": "perro", "back": "dog"},
    {"type": "basic", "front": "gato", "back": "cat", "reversed": true},
    {"type": "cloze", "text": "El {{c1::sol}} brilla en el {{c2::cielo}}"}
  ]
}
```

---

## Your Mission

Build the MVP as specified: a Tauri + Leptos + SQLite desktop app with FSRS v6 scheduling, Anki import, and a clean keyboard-first UI.

---

## Critical Instructions

### 1. Adhere to the Spec

The spec is the source of truth. Every constraint, type definition, and behavior is intentional.

- **Domain types** (Section 4): Implement exactly as specified
- **Constraints** (Section 8): These are non-negotiable, especially negative constraints (N1-N4)
- **Edge cases** (Section 9): Handle all listed cases
- **Module architecture** (EXT-B): Respect the dependency rules and boundaries

If you encounter ambiguity, check the spec's examples (Section 11) first. If still unclear, make a reasonable choice and document it with a `// SPEC: assumption` comment.

### 2. Rust & Cargo Best Practices

**Project setup:**
```bash
# Use workspace for frontend/backend separation
cargo new recall --name recall
cd recall
cargo tauri init
```

**Code quality:**
- `#![warn(clippy::all, clippy::pedantic)]` in lib.rs
- `#![deny(unsafe_code)]` unless absolutely necessary
- Use `thiserror` for error types, not strings
- Prefer `&str` over `String` in function parameters
- Use `impl Trait` for return types where appropriate
- Document public APIs with `///` doc comments

**Dependencies:**
- Pin major versions in Cargo.toml (`package = "1"` not `package = "*"`)
- Use `cargo deny` for license and security audits
- Minimize dependencies - don't add crates for trivial functionality

**Structure:**
- One module per file, not inline modules
- `mod.rs` only for re-exports, logic in named files
- Tests in same file (`#[cfg(test)]`) for unit tests
- Integration tests in `tests/` directory

### 3. Test/Lint/Commit Frequently

**After every logical unit of work:**

```bash
# 1. Format
cargo fmt

# 2. Lint (fix warnings before committing)
cargo clippy -- -D warnings

# 3. Test
cargo test

# 4. Commit with descriptive message
git add -A
git commit -m "feat(module): description of change"
```

**Commit message format:**
- `feat(scope):` new feature
- `fix(scope):` bug fix
- `refactor(scope):` code change that neither fixes nor adds
- `test(scope):` adding tests
- `docs(scope):` documentation only

**Commit frequently** - small, focused commits. Don't accumulate large uncommitted changes.

### 4. Implementation Order

Follow this sequence to build incrementally with working code at each step:

#### Phase 1: Foundation ✅
1. [x] Initialize Tauri + Leptos project structure
2. [x] Set up SQLite with rusqlite, create migrations
3. [x] Implement domain types (`domain/types.rs`)
4. [x] Create database schema and basic CRUD for Deck

**Checkpoint:** Can create/list/delete decks via Tauri commands ✅

#### Phase 2: Core Card System ✅
5. [x] Implement Note and Card types with DB layer
6. [x] Add card creation (Basic type first)
7. [x] Add cloze parsing and card generation
8. [x] Wire up to frontend with basic card editor

**Checkpoint:** Can create cards and see them in a deck ✅

#### Phase 3: Review Engine ✅
9. [x] Integrate `fsrs` crate (v2.0 API with MemoryState)
10. [x] Implement Scheduler trait and FsrsScheduler
11. [x] Build review session logic (due cards, new card limits)
12. [x] Create review UI with keyboard navigation

**Checkpoint:** Can review cards, scheduling works correctly ✅

**Phase 3 Implementation Notes:**
- Review UI at `/review/:id` with card flip, answer buttons
- Keyboard: Space (flip/Good), 1/k (Again), 2/j (Good), 3/l (Easy)
- Time estimate in header ("~X min")
- Session complete: "Done for today!" with card count
- Response time tracking for analytics

#### Phase 3.5: CLI ✅
- [x] `recall-cli` binary for batch card creation
- [x] Commands: `list-decks`, `create-deck`, `import`
- [x] JSON import from file or stdin
- [x] Supports basic and cloze cards

#### Phase 4: Anki Import ✅
13. [x] Parse .apkg ZIP structure
14. [x] Extract collection.anki2 SQLite database
15. [x] Convert Anki notes to Recall notes (Basic, Reversed, Cloze)
16. [x] Handle media files (copied to app data, asset protocol serving)
17. [x] Import UI with file picker dialog

**Checkpoint:** Can import real Anki decks ✅

**Phase 4 Implementation Notes:**
- Import via "Import Anki Deck" button on home page
- File picker filters for .apkg files
- Media stored in `~/Library/Application Support/com.recall.app/media/`
- Images rendered via Tauri asset protocol
- Tested with 5001-note Spanish vocabulary deck (10002 cards, 9882 media files)

#### Phase 5: Polish ✅
18. [x] Progress/stats display
19. [x] Theme toggle (dark/light)
20. [x] Card quality warnings (validation.rs)
21. [x] Performance optimization (<50ms latency)
22. [ ] Manual verification checklist (M1-M5) - ongoing

**Checkpoint:** MVP complete, ready for daily use ✅

**Phase 5 Implementation Notes:**
- Stats page at `/stats` with card counts, streak, retention rate, time invested
- Navigation links in home page header (Stats, Settings)
- Theme toggle in Settings page with Dark/Light options
- Theme persisted to localStorage, applied on app load
- Performance verified with 5000+ card deck

### 5. Testing Strategy

**Unit tests** - test domain logic in isolation:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloze_parsing_extracts_deletions() {
        let text = "El {{c1::perro}} es {{c2::grande}}";
        let clozes = parse_cloze(text);
        assert_eq!(clozes.len(), 2);
        assert_eq!(clozes[0].answer, "perro");
    }
}
```

**Integration tests** - test DB + commands together:
```rust
// tests/integration/card_crud.rs
#[test]
fn create_and_retrieve_card() {
    let db = setup_test_db();
    let deck = create_deck(&db, "Test").unwrap();
    let note = create_basic_note(&db, deck.id, "front", "back").unwrap();

    let cards = get_cards_for_deck(&db, deck.id).unwrap();
    assert_eq!(cards.len(), 1);
}
```

**Property tests** (use `proptest` crate) for invariants:
```rust
proptest! {
    #[test]
    fn reps_always_gte_lapses(reviews in prop::collection::vec(any::<Rating>(), 1..100)) {
        let mut card = new_card();
        for rating in reviews {
            card = apply_review(card, rating);
            prop_assert!(card.reps >= card.lapses);
        }
    }
}
```

### 6. Frontend Guidelines

**Leptos patterns:**
- Use signals for reactive state
- Components in separate files under `components/`
- Keep components small and focused
- Use `#[component]` macro for all components

**Styling:**
- CSS in `styles/global.css`
- Use CSS custom properties for theming
- No CSS frameworks - keep it minimal and distinctive
- Follow the aesthetic guidelines in the spec (minimal, creative, not generic)

**Tauri IPC:**
```rust
// Backend command
#[tauri::command]
async fn get_decks(state: State<'_, AppState>) -> Result<Vec<Deck>, String> {
    state.db.get_all_decks().map_err(|e| e.to_string())
}

// Frontend call (use camelCase for args!)
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Args { deck_id: String }
let result = invoke::<_, Vec<Card>>("get_cards", &Args { deck_id }).await;
```

---

## Key Files

```
recall/
├── Cargo.toml                    # Workspace manifest
├── src-tauri/
│   ├── Cargo.toml               # Backend dependencies
│   ├── tauri.conf.json          # Tauri config
│   ├── src/
│   │   ├── main.rs              # Tauri entry point
│   │   ├── lib.rs               # Library root
│   │   ├── bin/cli.rs           # recall-cli binary
│   │   ├── commands/            # Tauri IPC handlers
│   │   ├── db/                  # Database layer
│   │   ├── domain/              # Core types and logic
│   │   ├── import/              # Anki import
│   │   └── scheduler/           # FSRS integration
├── src/
│   ├── lib.rs                   # Leptos app root
│   ├── app.rs                   # Router setup
│   ├── invoke.rs                # Tauri IPC wrapper
│   ├── types.rs                 # Frontend types
│   ├── pages/                   # Page components
│   │   ├── home.rs              # Deck list
│   │   ├── deck.rs              # Card list + editors
│   │   ├── review.rs            # Review session
│   │   ├── settings.rs          # Settings page (theme toggle)
│   │   └── stats.rs             # Progress/stats page
│   └── styles/global.css        # All styles
├── migrations/
│   └── 001_initial.sql          # DB schema
└── SPEC.md                      # Full specification
```

---

## Success Criteria

The implementation is complete when:

1. All automated tests pass (`cargo test`)
2. No clippy warnings (`cargo clippy -- -D warnings`)
3. Manual verification M1-M5 from spec Section 10.6 pass
4. You can personally use the app to study Spanish flashcards

Good luck. Build something you'd want to use every day.
