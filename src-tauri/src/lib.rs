//! Recall - A modern spaced repetition application
//!
//! This crate provides the backend logic for the Recall app, including:
//! - Domain types for cards, notes, and scheduling
//! - `SQLite` database layer
//! - FSRS v6 scheduling integration
//! - Anki .apkg import functionality

#![warn(clippy::all, clippy::pedantic)]
#![deny(unsafe_code)]
// Allow common patterns that are fine in this codebase
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::missing_panics_doc)]
#![allow(clippy::needless_pass_by_value)]
#![allow(clippy::must_use_candidate)]
#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::cast_precision_loss)]
#![allow(clippy::cast_lossless)]
#![allow(clippy::enum_glob_use)]
#![allow(clippy::match_same_arms)]
#![allow(clippy::doc_markdown)]
#![allow(clippy::map_unwrap_or)]
#![allow(clippy::bool_to_int_with_if)]
#![allow(clippy::format_push_string)]

pub mod commands;
pub mod db;
pub mod domain;
pub mod import;
pub mod scheduler;

use std::sync::Mutex;

/// Application state shared across all Tauri commands
pub struct AppState {
    pub db: Mutex<db::Database>,
}
