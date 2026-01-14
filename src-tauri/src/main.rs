//! Recall application entry point

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use recall_lib::commands;
use recall_lib::db;
use recall_lib::AppState;
use std::sync::Mutex;
use tauri::Manager;

fn main() {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    tracing::info!("Starting Recall...");

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            // Initialize database in app data directory
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to get app data dir");
            std::fs::create_dir_all(&app_data_dir).expect("failed to create app data dir");

            let db_path = app_data_dir.join("recall.db");
            tracing::info!("Database path: {}", db_path.display());

            let database = db::Database::open(&db_path).expect("failed to open database");

            app.manage(AppState {
                db: Mutex::new(database),
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Deck commands
            commands::deck::create_deck,
            commands::deck::get_decks,
            commands::deck::get_deck,
            commands::deck::update_deck_settings,
            commands::deck::delete_deck,
            // Card commands
            commands::card::create_note,
            commands::card::get_cards_for_deck,
            commands::card::get_card,
            commands::card::delete_note,
            // Review commands
            commands::review::get_study_session,
            commands::review::get_next_review_card,
            commands::review::submit_review,
            // Stats commands
            commands::stats::get_progress,
            // Import commands
            commands::import::import_anki_deck,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Recall");
}
