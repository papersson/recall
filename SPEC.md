# SPEC: Recall (Spaced Repetition App)

**Version:** 1.0
**Last Updated:** 2026-01-13
**Status:** Approved

---

## 1. PURPOSE

A modern spaced repetition app replacing Anki. Solves three core problems: intimidating UX, tedious card creation, and painful sync experience.

**Success criteria** (within 2 weeks of Spanish learning):
- User completes daily reviews without friction
- Creating cards is fast and guided with quality warnings
- Progress is visible without guilt mechanics
- All existing Anki decks imported successfully

---

## 2. SCOPE

### IN SCOPE (MVP - Desktop Only)
- Desktop app (Tauri + Leptos + SQLite)
- Card types: Basic (front→back), Cloze deletion
- Card creation with soft quality warnings
- Review sessions: configurable new card limit + time estimate display
- FSRS v6 scheduling algorithm
- Anki .apkg import: cards + media (scheduling state discarded)
- Progress visualization: cards learned graph, time invested, non-punishing streak
- Keyboard-first: Space flip, 1/2/3 answers, vim-style (j/k/l)
- Theme: Dark/Light with manual toggle
- Visual design: Minimal, distinctive typography, creative color palette (not generic)

### IN SCOPE (Post-MVP)
- Cross-device sync (last-write-wins conflict resolution)
- Mobile app (platform TBD)

### OUT OF SCOPE
- Social features (sharing, leaderboards, friends)
- AI card generation
- Gamification (XP, achievements, punishing streaks)
- Web app
- Public deck marketplace
- Nested decks (flat only)
- Tags (cards belong to exactly one deck)

---

## 3. DEFINITIONS

| Term | Definition |
|------|------------|
| **Card** | Single flashcard with front (question) and back (answer) |
| **Note** | Source data that generates one card (Basic) or multiple (Cloze with multiple deletions) |
| **Deck** | Flat container of cards, no nesting |
| **Review** | User sees front, reveals back, rates recall (Again/Good/Easy) |
| **Interval** | Days until card is scheduled for review again |
| **Retention** | Percentage of cards recalled correctly when due |
| **Stability** | FSRS parameter: days until retention drops to 90% |
| **Difficulty** | FSRS parameter: 0.0-1.0, affects how fast stability grows |
| **New Card** | Card never reviewed (state=New) |
| **Due Card** | Card whose scheduled review date ≤ today |
| **Learning Card** | Card in initial learning phase (short intervals) |
| **Mature Card** | Card with interval > 21 days |

---

## 4. DOMAIN TYPES

```rust
use chrono::{DateTime, Utc};
use uuid::Uuid;

// Identifiers
type CardId = Uuid;
type DeckId = Uuid;
type NoteId = Uuid;

// Content types
type RichText = String;  // Plain text, may contain {{c1::cloze}} markers

// Note generates cards
enum NoteType {
    Basic {
        front: RichText,
        back: RichText,
        reversed: bool,  // If true, also generate back→front card
    },
    Cloze {
        text: RichText,  // Contains {{c1::...}}, {{c2::...}}, etc.
    },
}

struct Note {
    id: NoteId,
    deck_id: DeckId,
    note_type: NoteType,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

// Card is a reviewable item derived from Note
struct Card {
    id: CardId,
    note_id: NoteId,
    card_ordinal: u8,      // 0 for basic, 0/1/2... for cloze indices
    scheduling: SchedulingState,
}

// FSRS scheduling state
struct SchedulingState {
    due: DateTime<Utc>,
    stability: f32,        // Days until 90% retention
    difficulty: f32,       // 0.0 (easy) to 1.0 (hard)
    elapsed_days: u32,     // Days since last review
    scheduled_days: u32,   // Days that were scheduled
    reps: u32,             // Total successful reviews
    lapses: u32,           // Times forgotten (rated Again)
    state: LearningState,
}

enum LearningState {
    New,         // Never reviewed
    Learning,    // Initial learning (short intervals)
    Review,      // Graduated to long-term review
    Relearning,  // Forgot, back to short intervals
}

// Review input
enum Rating {
    Again,  // Did not recall - reset
    Good,   // Recalled correctly - standard interval
    Easy,   // Recalled instantly - extended interval
}

struct ReviewLog {
    card_id: CardId,
    rating: Rating,
    reviewed_at: DateTime<Utc>,
    response_time_ms: Option<u32>,
    scheduled_days: u32,
    elapsed_days: u32,
    state_before: LearningState,
    state_after: LearningState,
}

// Deck configuration
struct Deck {
    id: DeckId,
    name: String,  // Non-empty, max 100 chars
    settings: DeckSettings,
    created_at: DateTime<Utc>,
}

struct DeckSettings {
    new_cards_per_day: u16,      // Default: 20, range: 0-9999
    desired_retention: f32,      // Default: 0.90, range: 0.70-0.97 (advanced setting)
}

// Session state
struct StudySession {
    deck_id: DeckId,
    new_cards_remaining: u16,
    due_cards: Vec<CardId>,
    estimated_minutes: u8,
}

// Progress statistics
struct Progress {
    total_cards: u32,
    cards_new: u32,
    cards_learning: u32,
    cards_review: u32,
    cards_mature: u32,          // interval > 21 days
    streak_days: u32,           // Consecutive days with ≥1 review
    streak_start: Option<DateTime<Utc>>,
    total_reviews: u64,
    total_time_seconds: u64,
    retention_rate_30d: Option<f32>,  // None if <30 days of data
}
```

### State Machine: Card Learning State

```
            ┌─────────────────────────────────────────┐
            │                                         │
            ▼                                         │
    ┌───────────┐    Good/Easy    ┌──────────────┐   │
    │    New    │ ──────────────▶ │   Learning   │   │
    └───────────┘                 └──────────────┘   │
                                        │            │
                                        │ Graduated  │
                                        ▼            │
                                 ┌──────────────┐   │
                      Again      │    Review    │ ◀─┘
                    ┌──────────▶ └──────────────┘
                    │                   │
                    │                   │ Again
            ┌───────────────┐          │
            │  Relearning   │ ◀────────┘
            └───────────────┘
                    │
                    │ Good/Easy (re-graduated)
                    └──────────────────────────────▶ Review
```

| From | Event | To | Side Effects |
|------|-------|-----|--------------|
| New | Good/Easy | Learning | Schedule first learning step |
| Learning | Good (step complete) | Review | Graduate, schedule with initial interval |
| Learning | Again | Learning | Reset to first step |
| Review | Good | Review | FSRS calculates next interval |
| Review | Easy | Review | FSRS extends interval |
| Review | Again | Relearning | Increment lapses, short interval |
| Relearning | Good/Easy | Review | Re-graduate with adjusted stability |

---

## 5. INPUTS

### Card Creation (via Note)

| Field | Type | Required | Constraints |
|-------|------|----------|-------------|
| deck_id | DeckId | Yes | Must exist in database |
| note_type | NoteType | Yes | Basic or Cloze |
| front | String | Yes (Basic) | Non-empty, 1-10,000 chars |
| back | String | Yes (Basic) | Non-empty, 1-10,000 chars |
| reversed | bool | No (Basic) | Default: false |
| text | String | Yes (Cloze) | 1-10,000 chars, must contain ≥1 `{{c\d::...}}` |

**On invalid input**:
- Empty required field → Reject with field-specific error
- Cloze without markers → Reject with "No cloze deletions found"
- Content too long → Reject with "Content exceeds 10,000 character limit"

### Review Input

| Field | Type | Required | Constraints |
|-------|------|----------|-------------|
| card_id | CardId | Yes | Must exist, must be due or in learning |
| rating | Rating | Yes | Again, Good, or Easy |
| response_time_ms | u32 | No | 0-300,000 (5 min max) |

### Anki Import

| Field | Type | Required | Constraints |
|-------|------|----------|-------------|
| file_path | PathBuf | Yes | Exists, readable, .apkg extension |
| deck_name | Option<String> | No | If provided, override deck name from file |

**On invalid input**:
- File not found → Error with path
- Not valid .apkg → Error "Invalid Anki package format"
- Corrupt zip → Error "Package file is corrupted"

---

## 6. OUTPUTS

### Study Session Query
```rust
struct StudySessionInfo {
    deck_id: DeckId,
    deck_name: String,
    new_available: u16,        // New cards available today
    new_limit_remaining: u16,  // How many more new cards allowed
    due_count: u32,            // Cards due for review
    learning_count: u32,       // Cards in learning/relearning
    estimated_minutes: u8,     // Based on 8 seconds per card average
}
```

### Review Result
```rust
struct ReviewResult {
    card_id: CardId,
    new_state: LearningState,
    next_due: DateTime<Utc>,
    interval_days: f32,        // For display: "Next review in X days"
    session_complete: bool,    // True if no more cards in session
}
```

### Import Result
```rust
enum ImportResult {
    Success {
        deck_id: DeckId,
        cards_imported: u32,
        media_imported: u32,
        notes_skipped: u32,    // Unsupported note types
    },
    Failed {
        error: ImportError,
    },
}
```

---

## 7. INVARIANTS

| ID | Property | Type | Verification |
|----|----------|------|--------------|
| INV-1 | `cards.count() == SUM(decks.map(d → d.card_count))` | Conservation | Unit test after every mutation |
| INV-2 | `streak_days` only increases by 1 or resets to 1 | Monotonic | Unit test |
| INV-3 | `card.due >= card.last_reviewed` after any review | Temporal | FSRS invariant |
| INV-4 | Export → Import → Export = identical content | Round-trip | Property test |
| INV-5 | `card.reps >= card.lapses` always | Relationship | Type constraint |
| INV-6 | All CardIds reference existing NoteIds | Referential | Foreign key constraint |

---

## 8. CONSTRAINTS

### PRIORITY ORDER (highest first)
1. **Data Safety** — N1, N2
2. **Scheduling Correctness** — N3, P1
3. **Performance** — P4
4. **UX Consistency** — N4, P2, P3
5. **Polish** — S1, S2, S3

### POSITIVE CONSTRAINTS (MUST)

**[P1] FSRS v6 Algorithm**
- Statement: MUST use FSRS v6 for all interval calculations
- Rationale: 20-30% more efficient than SM-2, proven on 10k+ users
- Verification: Integration with `fsrs-rs` crate, benchmark tests

**[P2] Anki Import Completeness**
- Statement: MUST import all card content and media from valid .apkg files
- Statement: MUST support Basic, Basic (reversed), and Cloze note types
- Rationale: Dealbreaker if existing decks are stranded
- Verification: Import test suite with real .apkg files

**[P3] Time Estimate Display**
- Statement: MUST display estimated session duration before starting review
- Statement: Estimate = (new_cards + due_cards) * 8 seconds / 60, rounded
- Rationale: Core UX promise: "~12 min today" reduces anxiety
- Verification: UI integration test

**[P4] Response Latency**
- Statement: Card flip MUST complete render in <50ms
- Statement: Answer submission MUST persist and show next card in <50ms
- Rationale: Native feel, not web-app sluggishness
- Verification: Benchmark tests with 10k card database

**[P5] Keyboard Navigation**
- Statement: MUST support: Space (flip/Good), 1 (Again), 2 (Good), 3 (Easy)
- Statement: MUST support: j (flip/Good), k (Again), l (Easy) as vim alternative
- Rationale: Power users expect keyboard-first
- Verification: Manual test, keybinding documentation

### NEGATIVE CONSTRAINTS (MUST NOT)

**[N1] No Data Loss on Crash**
- Statement: MUST NOT lose any committed card/review data on app crash or power loss
- Rationale: Trust-destroying, would send user back to Anki
- Verification: SQLite WAL mode enabled, crash recovery tests

**[N2] No Silent Corruption**
- Statement: MUST NOT silently corrupt data - all errors must surface to user
- Rationale: Hidden corruption is worse than visible failure
- Verification: Error handling audit, no swallowed Results

**[N3] No Broken Scheduling**
- Statement: MUST NOT show same card 3+ times in one session after rating Good/Easy
- Statement: MUST NOT show card with reps≥5 and state=Review at interval <7 days
- Statement: MUST NOT allow retention to drift below desired_retention - 5%
- Rationale: Core value proposition; bad scheduling = useless app
- Verification: Session simulation tests, retention tracking

**[N4] No Guilt Mechanics**
- Statement: MUST NOT display "streak lost", "you missed X days", or red warning indicators
- Statement: MUST NOT hide or diminish progress display when streak breaks
- Statement: Streak display MUST be neutral/positive only (e.g., "Current streak: 1 day")
- Rationale: User explicitly rejected punishment mechanics
- Verification: UX copy review, design audit

### PREFERENCES (SHOULD)

**[S1] Card Quality Warnings**
- Statement: SHOULD display non-blocking warning when card appears to have:
  - Multiple concepts (detected: commas/bullets in answer)
  - Missing context (detected: single word with multiple translations)
  - Prose explanation (detected: >50 words in answer)
- Override: User can dismiss and save anyway
- Verification: Heuristic detection tests

**[S2] Graceful Degradation**
- Statement: SHOULD handle unsupported Anki note types by extracting first field as front, second as back
- Statement: SHOULD warn user about skipped/converted notes
- Override: Accept partial import over total failure

**[S3] Responsive Import**
- Statement: SHOULD show progress indicator during import
- Statement: SHOULD not block UI during import (background thread)
- Override: Small imports (<100 cards) may block briefly

---

## 9. EDGE CASES

| Case | Condition | Behavior |
|------|-----------|----------|
| Empty deck | Deck has 0 cards | Show "Add your first card" prompt |
| All done | No cards due, new limit reached | Show "Done for today!" with stats |
| No decks | First launch | Show welcome screen + create deck |
| Huge import | >10,000 cards | Background import with progress, non-blocking |
| Corrupt .apkg | Invalid zip or missing collection.anki2 | Error message, no partial import state |
| Midnight rollover | User reviewing at 11:59pm → 12:00am | New day: reset new card counts |
| Long break | 30+ days since last review | FSRS handles gracefully, may show more due |
| Zero new cards setting | new_cards_per_day = 0 | Only show due cards |
| Card deletion | Delete card mid-session | Skip, continue to next |
| Deck deletion | Delete deck with cards | Cascade delete all cards in deck |
| Cloze with 0 deletions | User removes all {{c::}} markers | Error on save, require ≥1 cloze |

---

## 10. VERIFICATION STRATEGY

### 10.1 What Types Prove

| Property | Mechanism |
|----------|-----------|
| CardId is UUID | Type alias - no invalid values possible |
| Rating is exactly 3 options | Enum - exhaustive match required |
| LearningState is exactly 4 options | Enum |
| desired_retention in 0.70-0.97 | Validation in setter (not type, needs runtime check) |

### 10.2 Unit Test Scenarios

| ID | Scenario | Given | When | Then |
|----|----------|-------|------|------|
| U1 | Create basic card | Empty deck "Spanish" | Create note front="perro" back="dog" | Card exists, state=New, due=now |
| U2 | Create reversed card | Empty deck | Create note reversed=true | Two cards created (forward + reverse) |
| U3 | Create cloze card | Empty deck | Create note "El {{c1::perro}} {{c2::grande}}" | Two cards created (c1 and c2) |
| U4 | First review Good | New card | Rate Good | State→Learning, due in 1-10 min |
| U5 | Graduate to Review | Card in Learning, last step | Rate Good | State→Review, interval=1-3 days |
| U6 | Mature card Good | Card with 30-day interval | Rate Good | Interval increases (not decreases) |
| U7 | Again resets | Card in Review, interval=30d | Rate Again | State→Relearning, lapses++, short interval |
| U8 | Session respects limit | Deck with 50 new, limit=10 | Query session | new_available=10, not 50 |
| U9 | Cloze parsing | Text "{{c1::hidden}}" | Parse | Front="[...]", back="hidden" |
| U10 | Empty deck query | Deck with 0 cards | Query session | Returns empty session, estimated_minutes=0 |

### 10.3 Mock Definitions

```rust
// Mock for FSRS scheduler (for isolation testing)
struct MockScheduler {
    next_interval: f32,
    next_state: LearningState,
}

impl Scheduler for MockScheduler {
    fn schedule(&self, _card: &Card, _rating: Rating) -> SchedulingResult {
        SchedulingResult {
            due: Utc::now() + Duration::days(self.next_interval as i64),
            state: self.next_state,
            // ... other fields from mock config
        }
    }
}

// Mock for file system (import testing)
struct MockFileSystem {
    files: HashMap<PathBuf, Vec<u8>>,
}
```

| Dependency | Mock Type | Behavior |
|------------|-----------|----------|
| FSRS Scheduler | Stub | Returns configured interval/state |
| File System | Fake | In-memory file map |
| Clock | Stub | Returns fixed or advancing time |

### 10.4 Property-Based Tests

| ID | Property | Generator | Assertion |
|----|----------|-----------|-----------|
| PB1 | Round-trip export/import | Random valid deck with cards | `export(db) → import(new_db) → export == original` |
| PB2 | Interval monotonic on Good | Random Review card, rate Good | `new_interval >= old_interval` |
| PB3 | Reps ≥ Lapses | Random sequence of reviews | `card.reps >= card.lapses` always |
| PB4 | New cards respect limit | Random deck size, random limit | `session.new_available <= limit` |

### 10.5 Integration Tests

| ID | Components | Flow | Expected |
|----|------------|------|----------|
| I1 | Import→DB→Query | Import test.apkg | All cards queryable, media files in storage |
| I2 | Review→FSRS→DB | Rate card Good | scheduling_state updated, review_log created |
| I3 | UI→Command→DB→UI | Create card via UI | Card visible in deck after refresh |
| I4 | Session→Review→Stats | Complete 10 reviews | streak updated, retention calculated |

### 10.6 Manual Verification Checklist

| ID | Verification | Steps | Expected | Status |
|----|--------------|-------|----------|--------|
| M1 | Basic flow | Create deck "Test", add 5 cards, review all rating Good | Cards schedule to future dates, session shows "Done" | ⬜ |
| M2 | Anki import | Download Spanish deck from AnkiWeb, import .apkg | All cards visible with correct content, images display | ⬜ |
| M3 | Scheduling sanity | Use for 3 days, rating cards honestly | Due cards feel appropriately timed, not too early/late | ⬜ |
| M4 | Performance | Import 1000-card deck, rapidly review 50 cards | No perceptible lag on flip or answer | ⬜ |
| M5 | Crash recovery | Force-quit app during review | On relaunch: last completed review saved, current lost | ⬜ |
| M6 | Extended use | Daily reviews for 7 days | Retention feels right, no data anomalies | ⬜ |
| M7 | Theme toggle | Switch dark↔light | All text readable, no broken styles | ⬜ |

**Completion = All automated tests pass + M1-M5 ✅ (M6-M7 ongoing)**

---

## 11. EXAMPLES

### 11.1 Valid Cards

**[V1] Basic vocabulary**
```
Note Type: Basic
Front: "perro"
Back: "dog"
Reversed: false
→ Creates 1 card: perro → dog
```
Why correct: Single concept, clear mapping, one direction

**[V2] Bidirectional vocabulary**
```
Note Type: Basic
Front: "el gato"
Back: "the cat"
Reversed: true
→ Creates 2 cards:
   - el gato → the cat
   - the cat → el gato
```
Why correct: User explicitly chose bidirectional

**[V3] Sentence cloze**
```
Note Type: Cloze
Text: "El {{c1::perro}} es {{c2::grande}}"
→ Creates 2 cards:
   - Card 1: "El [...] es grande" → "perro"
   - Card 2: "El perro es [...]" → "grande"
```
Why correct: Context preserved, single cloze per card

### 11.2 Invalid Cards (Warnings)

**[I1] Multiple concepts** (Warning: S1)
```
Front: "perro, gato, pájaro"
Back: "dog, cat, bird"
```
Warning shown: "This card has multiple items. Consider splitting into separate cards."
User can dismiss and save anyway.

**[I2] Ambiguous without context** (Warning: S1)
```
Front: "hacer"
Back: "to do, to make"
```
Warning shown: "This word has multiple meanings. Consider adding a sentence for context."
User can dismiss and save anyway.

**[I3] Prose answer** (Warning: S1)
```
Front: "How do -ar verbs conjugate?"
Back: "To conjugate -ar verbs in present tense, remove -ar and add: -o, -as, -a, -amos, -áis, -an. For example, hablar becomes hablo, hablas, habla..."
```
Warning shown: "Long answers are harder to review. Consider breaking into specific examples."

### 11.3 Invalid Input (Errors)

**[E1] Empty front**
```
Front: ""
Back: "dog"
```
Error: "Front of card cannot be empty"

**[E2] Cloze without deletions**
```
Note Type: Cloze
Text: "El perro es grande"
```
Error: "Cloze note must contain at least one {{c1::...}} deletion"

**[E3] Invalid .apkg**
```
Import file: "notes.txt"
```
Error: "Invalid file format. Expected .apkg Anki package."

---

## 12. ASSUMPTIONS

### Environmental
- Primary development on macOS (will support Windows/Linux post-MVP)
- SQLite available via rusqlite crate
- ~1GB storage available for app + data + media
- Rust 1.75+ toolchain available

### Input Quality
- .apkg files are exports from Anki 2.1+ (not Anki 1.x)
- User creates cards with UTF-8 text
- Media files in .apkg are standard formats (jpg, png, mp3, wav)

### FSRS
- `fsrs-rs` crate provides accurate FSRS v6 implementation
- Default parameters (trained on 10k users) are acceptable for MVP

### If Assumptions Fail

| Assumption | If Violated |
|------------|-------------|
| Valid .apkg from Anki 2.1+ | Reject with version error, link to supported versions |
| Storage available | Warn before running out, prevent import if <100MB |
| fsrs-rs accuracy | Log anomalies, surface to user if intervals seem wrong |

---

## 13. OPEN QUESTIONS

All resolved. Spec is ready for implementation.

---

# EXT-A: PROJECT SETUP

### Directory Structure

```
recall/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs              # Tauri entry point
│   │   ├── lib.rs               # Library root
│   │   ├── commands/            # Tauri IPC command handlers
│   │   │   ├── mod.rs
│   │   │   ├── deck.rs
│   │   │   ├── card.rs
│   │   │   ├── review.rs
│   │   │   ├── import.rs
│   │   │   └── stats.rs
│   │   ├── db/                  # Database layer
│   │   │   ├── mod.rs
│   │   │   ├── schema.rs
│   │   │   ├── deck.rs
│   │   │   ├── card.rs
│   │   │   └── review.rs
│   │   ├── domain/              # Core types and logic
│   │   │   ├── mod.rs
│   │   │   ├── types.rs
│   │   │   ├── card.rs
│   │   │   ├── scheduling.rs
│   │   │   └── validation.rs
│   │   ├── import/              # Anki import
│   │   │   ├── mod.rs
│   │   │   ├── apkg.rs
│   │   │   └── parser.rs
│   │   └── scheduler/           # FSRS integration
│   │       ├── mod.rs
│   │       └── fsrs.rs
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── build.rs
├── src/                         # Leptos frontend
│   ├── lib.rs
│   ├── app.rs                   # Main app component
│   ├── components/
│   │   ├── mod.rs
│   │   ├── review/              # Review session UI
│   │   │   ├── mod.rs
│   │   │   ├── card_view.rs
│   │   │   └── session.rs
│   │   ├── deck/                # Deck management
│   │   │   ├── mod.rs
│   │   │   ├── list.rs
│   │   │   └── settings.rs
│   │   ├── editor/              # Card creation/editing
│   │   │   ├── mod.rs
│   │   │   ├── basic.rs
│   │   │   └── cloze.rs
│   │   └── stats/               # Progress visualization
│   │       ├── mod.rs
│   │       └── charts.rs
│   ├── pages/
│   │   ├── mod.rs
│   │   ├── home.rs
│   │   ├── review.rs
│   │   ├── deck.rs
│   │   └── settings.rs
│   └── styles/
│       ├── mod.rs
│       ├── theme.rs
│       └── global.css
├── migrations/                  # SQLite migrations
│   └── 001_initial.sql
├── tests/
│   ├── unit/
│   ├── integration/
│   └── fixtures/                # Test .apkg files
├── Cargo.toml                   # Workspace manifest
├── Trunk.toml                   # Leptos build config
└── README.md
```

### Key Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| tauri | ^2.0 | Desktop app framework |
| leptos | ^0.6 | Reactive UI framework |
| rusqlite | ^0.31 | SQLite bindings |
| fsrs-rs | ^1.0 | FSRS v6 algorithm |
| zip | ^2.0 | .apkg extraction |
| serde | ^1.0 | Serialization |
| serde_json | ^1.0 | JSON handling |
| chrono | ^0.4 | Date/time |
| uuid | ^1.0 | ID generation |
| thiserror | ^1.0 | Error types |
| tokio | ^1.0 | Async runtime |
| tracing | ^0.1 | Logging |

### Build Commands

| Script | Command | Purpose |
|--------|---------|---------|
| dev | `cargo tauri dev` | Development with hot reload |
| build | `cargo tauri build` | Production binary |
| test | `cargo test --workspace` | All unit + integration tests |
| test:unit | `cargo test --lib` | Unit tests only |
| lint | `cargo clippy -- -D warnings` | Lint check |
| fmt | `cargo fmt --check` | Format check |

### CLI Tool (recall-cli)

A command-line tool for batch card creation, primarily for scripting and Claude Code integration.

**Build:**
```bash
cargo build -p recall --bin recall-cli
```

**Commands:**
| Command | Example | Purpose |
|---------|---------|---------|
| list-decks | `recall-cli list-decks` | Show all decks with card counts |
| create-deck | `recall-cli create-deck "Spanish"` | Create a new deck |
| import | `recall-cli import cards.json` | Import cards from JSON file |
| import (stdin) | `cat cards.json \| recall-cli import -` | Import cards from stdin |

**JSON Import Format:**
```json
{
  "deck": "Spanish",
  "cards": [
    {"type": "basic", "front": "perro", "back": "dog"},
    {"type": "basic", "front": "gato", "back": "cat", "reversed": true},
    {"type": "cloze", "text": "El {{c1::sol}} brilla en el {{c2::cielo}}"}
  ]
}
```

The CLI uses the same database as the Tauri app, so cards created via CLI appear immediately in the desktop app.

---

# EXT-B: MODULE ARCHITECTURE

### Module Diagram

```
┌──────────────────────────────────────────────────────────────────┐
│                         LEPTOS FRONTEND                          │
│  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐ │
│  │   Review   │  │   Editor   │  │   Decks    │  │   Stats    │ │
│  │   Page     │  │   Page     │  │   Page     │  │   Page     │ │
│  └─────┬──────┘  └─────┬──────┘  └─────┬──────┘  └─────┬──────┘ │
│        │               │               │               │         │
│        └───────────────┴───────────────┴───────────────┘         │
│                               │                                   │
│                    ┌──────────▼──────────┐                       │
│                    │   Tauri Commands    │                       │
│                    │   (IPC Bridge)      │                       │
│                    └──────────┬──────────┘                       │
└───────────────────────────────┼───────────────────────────────────┘
                                │
┌───────────────────────────────┼───────────────────────────────────┐
│                         RUST BACKEND                              │
│                    ┌──────────▼──────────┐                       │
│                    │      Commands       │ ◄── Entry points      │
│                    └──────────┬──────────┘                       │
│                               │                                   │
│         ┌─────────────────────┼─────────────────────┐            │
│         │                     │                     │            │
│    ┌────▼────┐          ┌─────▼─────┐         ┌────▼────┐       │
│    │ Domain  │          │ Scheduler │         │  Import │        │
│    │ (types, │          │  (FSRS)   │         │ (apkg)  │        │
│    │  logic) │          └─────┬─────┘         └────┬────┘        │
│    └────┬────┘                │                    │              │
│         │                     │                    │              │
│         └─────────────────────┼────────────────────┘              │
│                               │                                   │
│                    ┌──────────▼──────────┐                       │
│                    │         DB          │ ◄── SQLite layer      │
│                    └──────────┬──────────┘                       │
└───────────────────────────────┼───────────────────────────────────┘
                                │
                    ┌───────────▼───────────┐
                    │    SQLite Database    │
                    │    (recall.db)        │
                    └───────────────────────┘
```

### Interface Contracts

```rust
// Domain → Scheduler interface
pub trait Scheduler {
    fn schedule(
        &self,
        card: &SchedulingState,
        rating: Rating,
        now: DateTime<Utc>,
    ) -> SchedulingResult;

    fn get_retrievability(
        &self,
        card: &SchedulingState,
        now: DateTime<Utc>,
    ) -> f32;
}

// Commands → DB interface
pub trait CardRepository {
    fn create(&self, note: NewNote) -> Result<Note, DbError>;
    fn get(&self, id: CardId) -> Result<Option<Card>, DbError>;
    fn get_due(&self, deck_id: DeckId, limit: u32) -> Result<Vec<Card>, DbError>;
    fn update_scheduling(&self, id: CardId, state: SchedulingState) -> Result<(), DbError>;
    fn delete(&self, id: CardId) -> Result<(), DbError>;
}

pub trait DeckRepository {
    fn create(&self, name: &str) -> Result<Deck, DbError>;
    fn get_all(&self) -> Result<Vec<Deck>, DbError>;
    fn get(&self, id: DeckId) -> Result<Option<Deck>, DbError>;
    fn update_settings(&self, id: DeckId, settings: DeckSettings) -> Result<(), DbError>;
    fn delete(&self, id: DeckId) -> Result<(), DbError>;
}

pub trait ReviewRepository {
    fn log_review(&self, log: ReviewLog) -> Result<(), DbError>;
    fn get_stats(&self, since: DateTime<Utc>) -> Result<ReviewStats, DbError>;
}

// Import interface
pub trait Importer {
    fn import(&self, path: &Path, progress: impl Fn(ImportProgress)) -> Result<ImportResult, ImportError>;
}
```

### Dependency Rules

| Rule | Enforcement |
|------|-------------|
| Domain has no external deps except std/chrono/uuid | `Cargo.toml` features |
| Commands depend on Domain, DB, Scheduler | Module structure |
| DB only depends on Domain | No scheduler import in db/ |
| Scheduler only depends on Domain | Pure algorithm, no DB calls |
| Import depends on Domain, DB | For persisting imported cards |
| No circular dependencies | `cargo deny check` |

### Testability Seams

| Module | Test Strategy |
|--------|---------------|
| Domain | Pure unit tests, no mocks needed |
| Scheduler | Unit tests with fake time |
| DB | Integration tests with in-memory SQLite |
| Commands | Integration tests with test DB + mock scheduler |
| Import | Unit tests with fixture .apkg files |
| Frontend | Component tests (Leptos testing) |

---

# EXT-C: EXTERNAL DEPENDENCIES

### External Interfaces

```rust
// FSRS crate interface (external dependency)
// We wrap this in our own Scheduler trait for testability
use fsrs::{FSRS, MemoryState, Rating as FsrsRating};

pub struct FsrsScheduler {
    fsrs: FSRS,
    desired_retention: f32,
}

impl FsrsScheduler {
    pub fn new(desired_retention: f32) -> Self {
        Self {
            fsrs: FSRS::new(None), // Use default parameters
            desired_retention,
        }
    }
}

// Anki .apkg format (external file format)
// Structure: ZIP containing:
//   - collection.anki2 (SQLite database)
//   - media (JSON mapping of filenames)
//   - 0, 1, 2... (media files)
```

### Failure Modes

| Failure | Detection | Response |
|---------|-----------|----------|
| fsrs-rs panic | Should not panic on valid input | Log + use default interval |
| fsrs-rs invalid output | Interval < 0 or > 36500 | Clamp to valid range |
| .apkg missing collection.anki2 | Check ZIP entries | Error: "Invalid Anki package: missing database" |
| .apkg corrupt SQLite | rusqlite open fails | Error: "Corrupt Anki database" |
| .apkg unsupported note type | Note type not in Basic/Cloze | Warn + skip or best-effort convert |
| Media file missing | Referenced in card but not in ZIP | Import card without media, warn user |

### Retry Strategy

No retries needed - all operations are local. However, for robustness:

| Operation | On Failure |
|-----------|------------|
| DB write | Transaction rollback, surface error |
| Import | Rollback entire import, clean up partial state |
| FSRS calculation | Fallback to simple interval (2x previous) |

---

# EXT-D: CONCURRENCY MODEL

### Threading Model

| Aspect | Choice | Rationale |
|--------|--------|-----------|
| UI thread | Single (Leptos) | Standard reactive UI model |
| Backend | Tauri async (Tokio) | Non-blocking IPC |
| Database | Single connection with WAL | SQLite concurrency model |
| Import | Background task | Don't block UI for large imports |

### Parallelism

| Operation | Parallel? | Limit | Rationale |
|-----------|-----------|-------|-----------|
| Review submission | No | - | Sequential card-by-card |
| Card queries | No | - | Single DB connection |
| Import | Background | 1 | One import at a time |
| Stats calculation | Async | 1 | Non-blocking but serialized |

### Architecture

```
┌─────────────────────────────────────────────────────────┐
│                     UI Thread                           │
│                   (Leptos/WASM)                         │
│                        │                                │
│                        │ invoke()                       │
│                        ▼                                │
├─────────────────────────────────────────────────────────┤
│                  Tauri Runtime                          │
│                   (Tokio async)                         │
│                        │                                │
│         ┌──────────────┼──────────────┐                │
│         │              │              │                │
│         ▼              ▼              ▼                │
│    ┌─────────┐   ┌──────────┐   ┌──────────┐          │
│    │ Command │   │ Command  │   │  Import  │          │
│    │ Handler │   │ Handler  │   │  Task    │          │
│    └────┬────┘   └────┬─────┘   └────┬─────┘          │
│         │             │              │                 │
│         └─────────────┴──────────────┘                 │
│                       │                                │
│                       ▼                                │
│              ┌────────────────┐                        │
│              │  SQLite (WAL)  │                        │
│              │  Single Conn   │                        │
│              └────────────────┘                        │
└─────────────────────────────────────────────────────────┘
```

### Import Progress

```rust
// Import runs in background, reports progress via channel
pub struct ImportProgress {
    pub stage: ImportStage,
    pub cards_processed: u32,
    pub cards_total: u32,
    pub media_processed: u32,
    pub media_total: u32,
}

pub enum ImportStage {
    Extracting,
    ParsingDatabase,
    ImportingCards,
    ImportingMedia,
    Finalizing,
    Complete,
    Failed(String),
}
```

### Cancellation

| Trigger | What's Cancelled | Cleanup |
|---------|------------------|---------|
| User closes app during import | Import task | Rollback transaction, delete partial media |
| User cancels import | Import task | Same as above |
| App crash | All | WAL recovery on restart |

---

# EXT-E: ERROR TAXONOMY

### Error Types

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum RecallError {
    // Validation errors - user input problems
    #[error("Validation error: {field} - {message}")]
    Validation { field: String, message: String },

    // Database errors - internal storage problems
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    // Import errors - .apkg file problems
    #[error("Import error: {0}")]
    Import(#[from] ImportError),

    // Scheduler errors - FSRS calculation problems
    #[error("Scheduling error: {0}")]
    Scheduler(String),

    // Not found - entity doesn't exist
    #[error("{entity} not found: {id}")]
    NotFound { entity: String, id: String },
}

#[derive(Error, Debug)]
pub enum ImportError {
    #[error("File not found: {0}")]
    FileNotFound(PathBuf),

    #[error("Invalid Anki package: {0}")]
    InvalidFormat(String),

    #[error("Unsupported Anki version: expected 2.1+, found {0}")]
    UnsupportedVersion(String),

    #[error("Corrupt package: {0}")]
    Corrupt(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Import cancelled by user")]
    Cancelled,
}
```

### Handling Matrix

| Error Type | Logged? | Retried? | User Message |
|------------|---------|----------|--------------|
| Validation | No | No | Specific field error shown inline |
| Database | Yes (error) | No | "Something went wrong. Please restart the app." |
| Import::FileNotFound | No | No | "File not found: {path}" |
| Import::InvalidFormat | No | No | "This doesn't appear to be a valid Anki file." |
| Import::Corrupt | Yes (warn) | No | "This Anki file appears to be damaged." |
| Scheduler | Yes (error) | Fallback | Silent - use fallback interval |
| NotFound | No | No | "The {entity} you're looking for doesn't exist." |

### Error Propagation

```rust
// Commands return Result to frontend
#[tauri::command]
async fn create_card(note: NewNote) -> Result<Card, String> {
    // Convert internal errors to user-friendly strings
    create_card_impl(note)
        .map_err(|e| e.to_string())
}
```

---

## CHANGELOG

| Version | Date | Changes |
|---------|------|---------|
| 0.1 | 2026-01-13 | Initial draft from interview |
| 0.2 | 2026-01-13 | Added scope, examples, tech stack |
| 0.3 | 2026-01-13 | Added domain types, constraints, verification |
| 1.0 | 2026-01-13 | Complete spec with all extensions, approved |
