# Implementation Prompt: Recall

You are implementing **Recall**, a modern spaced repetition app. The complete specification is in `SPEC.md` in this directory. Read it thoroughly before writing any code.

---

## Current State (as of 2026-01-14)

**Completed:** Phases 1-2, Phase 3 backend
**App runs:** `cargo tauri dev` (requires `cargo install tauri-cli trunk --locked`)
**Tests pass:** `cargo test --workspace` (51 tests)
**Next task:** Phase 3 item 12 - Review UI with keyboard navigation

### Key Files for Phase 3:
- `src/pages/review.rs` - Review page (currently placeholder)
- `src-tauri/src/commands/review.rs` - Backend commands (implemented)
- `src-tauri/src/scheduler/fsrs.rs` - FSRS v6 scheduler (implemented)
- `src/styles/global.css` - Has `.review-card`, `.answer-buttons` styles ready

### Backend API for Review:
```rust
// Get session info (due count, time estimate)
get_study_session(deck_id: String) -> StudySession

// Get next card to review
get_next_review_card(deck_id: String) -> Option<ReviewCard>

// Submit rating (Again/Good/Easy)
submit_review(input: ReviewInput) -> ReviewResult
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

#### Phase 3: Review Engine (backend complete, UI pending)
9. [x] Integrate `fsrs` crate (v2.0 API with MemoryState)
10. [x] Implement Scheduler trait and FsrsScheduler
11. [x] Build review session logic (due cards, new card limits)
12. [ ] Create review UI with keyboard navigation ← **NEXT**

**Checkpoint:** Can review cards, scheduling works correctly

**Phase 3 Implementation Notes:**
- Backend commands ready: `get_study_session`, `get_next_review_card`, `submit_review`
- FSRS scheduler uses `fsrs` crate v2.0 API with `MemoryState` and `next_states()`
- Review page route exists at `/review/:id` but UI is placeholder
- Need: Card flip animation, answer buttons, keyboard bindings (Space, 1/2/3, j/k/l)
- Need: Time estimate display per SPEC P3

#### Phase 4: Anki Import
13. [ ] Parse .apkg ZIP structure
14. [ ] Extract collection.anki2 SQLite database
15. [ ] Convert Anki notes to Recall notes
16. [ ] Handle media files
17. [ ] Background import with progress

**Checkpoint:** Can import real Anki decks

#### Phase 5: Polish
18. [ ] Progress/stats display
19. [ ] Theme toggle (dark/light)
20. [x] Card quality warnings (validation.rs)
21. [ ] Performance optimization (<50ms latency)
22. [ ] Manual verification checklist (M1-M5)

**Checkpoint:** MVP complete, ready for daily use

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

// Frontend call
let decks = invoke::<_, Vec<Deck>>("get_decks", &()).await;
```

---

## Files to Create First

```
recall/
├── Cargo.toml                    # Workspace manifest
├── src-tauri/
│   ├── Cargo.toml               # Backend dependencies
│   ├── tauri.conf.json          # Tauri config
│   ├── src/
│   │   ├── main.rs              # Entry point
│   │   ├── lib.rs               # Library with #![warn(...)]
│   │   └── domain/
│   │       ├── mod.rs
│   │       └── types.rs         # Start here - domain types from spec
├── src/
│   ├── lib.rs                   # Leptos app root
│   ├── app.rs                   # Main component
│   └── main.rs                  # WASM entry
├── migrations/
│   └── 001_initial.sql          # DB schema
└── SPEC.md                      # Already exists
```

---

## Before You Start

1. Read `SPEC.md` completely
2. Set up the project structure
3. Run `cargo build` to verify setup
4. Make your first commit: `git init && git add -A && git commit -m "chore: initial project setup"`

Then proceed through the phases, testing and committing after each step.

---

## Success Criteria

The implementation is complete when:

1. All automated tests pass (`cargo test`)
2. No clippy warnings (`cargo clippy -- -D warnings`)
3. Manual verification M1-M5 from spec Section 10.6 pass
4. You can personally use the app to study Spanish flashcards

Good luck. Build something you'd want to use every day.
