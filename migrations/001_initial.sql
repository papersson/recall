-- Recall Database Schema v1
-- Per SPEC Section 4 (Domain Types)

-- Enable WAL mode for crash safety (per constraint N1)
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

-- ============================================================================
-- Decks
-- ============================================================================

CREATE TABLE IF NOT EXISTS decks (
    id TEXT PRIMARY KEY NOT NULL,           -- UUID
    name TEXT NOT NULL,                      -- Max 100 chars
    new_cards_per_day INTEGER NOT NULL DEFAULT 20,
    desired_retention REAL NOT NULL DEFAULT 0.90,
    created_at TEXT NOT NULL                 -- ISO 8601 datetime
);

CREATE INDEX IF NOT EXISTS idx_decks_name ON decks(name);

-- ============================================================================
-- Notes
-- ============================================================================

CREATE TABLE IF NOT EXISTS notes (
    id TEXT PRIMARY KEY NOT NULL,           -- UUID
    deck_id TEXT NOT NULL REFERENCES decks(id) ON DELETE CASCADE,
    note_type TEXT NOT NULL,                -- 'basic' or 'cloze'
    -- Basic fields (null for cloze)
    front TEXT,
    back TEXT,
    reversed INTEGER DEFAULT 0,             -- boolean
    -- Cloze fields (null for basic)
    cloze_text TEXT,
    -- Timestamps
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_notes_deck ON notes(deck_id);

-- ============================================================================
-- Cards
-- ============================================================================

CREATE TABLE IF NOT EXISTS cards (
    id TEXT PRIMARY KEY NOT NULL,           -- UUID
    note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    card_ordinal INTEGER NOT NULL DEFAULT 0,
    -- FSRS scheduling state
    due TEXT NOT NULL,                       -- ISO 8601 datetime
    stability REAL NOT NULL DEFAULT 0.0,
    difficulty REAL NOT NULL DEFAULT 0.0,
    elapsed_days INTEGER NOT NULL DEFAULT 0,
    scheduled_days INTEGER NOT NULL DEFAULT 0,
    reps INTEGER NOT NULL DEFAULT 0,
    lapses INTEGER NOT NULL DEFAULT 0,
    state INTEGER NOT NULL DEFAULT 0         -- LearningState enum
);

CREATE INDEX IF NOT EXISTS idx_cards_note ON cards(note_id);
CREATE INDEX IF NOT EXISTS idx_cards_due ON cards(due);
CREATE INDEX IF NOT EXISTS idx_cards_state ON cards(state);

-- Composite index for study session queries
CREATE INDEX IF NOT EXISTS idx_cards_study ON cards(state, due);

-- ============================================================================
-- Review Logs
-- ============================================================================

CREATE TABLE IF NOT EXISTS review_logs (
    id TEXT PRIMARY KEY NOT NULL,           -- UUID
    card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    rating INTEGER NOT NULL,                 -- 1=Again, 3=Good, 4=Easy
    reviewed_at TEXT NOT NULL,
    response_time_ms INTEGER,                -- nullable
    scheduled_days INTEGER NOT NULL,
    elapsed_days INTEGER NOT NULL,
    state_before INTEGER NOT NULL,
    state_after INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_review_logs_card ON review_logs(card_id);
CREATE INDEX IF NOT EXISTS idx_review_logs_date ON review_logs(reviewed_at);

-- ============================================================================
-- Statistics (denormalized for performance)
-- ============================================================================

CREATE TABLE IF NOT EXISTS daily_stats (
    date TEXT PRIMARY KEY NOT NULL,         -- YYYY-MM-DD
    reviews_count INTEGER NOT NULL DEFAULT 0,
    time_spent_seconds INTEGER NOT NULL DEFAULT 0,
    cards_learned INTEGER NOT NULL DEFAULT 0,
    retention_rate REAL                      -- nullable
);

-- Streak tracking
CREATE TABLE IF NOT EXISTS app_state (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

-- Initialize streak state
INSERT OR IGNORE INTO app_state (key, value) VALUES ('streak_days', '0');
INSERT OR IGNORE INTO app_state (key, value) VALUES ('streak_start', '');
INSERT OR IGNORE INTO app_state (key, value) VALUES ('last_review_date', '');
