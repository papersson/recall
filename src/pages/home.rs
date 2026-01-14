//! Home page - deck list

use crate::invoke::invoke_no_args;
use crate::types::DeckWithCounts;
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "dialog"], catch)]
    async fn open(options: JsValue) -> Result<JsValue, JsValue>;
}

/// Home page showing list of decks
#[component]
pub fn HomePage() -> impl IntoView {
    let (decks, set_decks) = signal(Vec::<DeckWithCounts>::new());
    let (loading, set_loading) = signal(true);
    let (error, set_error) = signal(Option::<String>::None);

    // Load decks on mount
    let load_decks = move || {
        spawn_local(async move {
            match invoke_no_args::<Vec<DeckWithCounts>>("get_decks").await {
                Ok(d) => set_decks.set(d),
                Err(e) => set_error.set(Some(e)),
            }
            set_loading.set(false);
        });
    };

    // Trigger initial load
    load_decks();

    let refresh = load_decks;

    view! {
        <div class="home-page">
            <header class="header">
                <h1>"Recall"</h1>
                <nav class="header-nav">
                    <a href="/stats" class="nav-link">"Stats"</a>
                    <a href="/settings" class="nav-link">"Settings"</a>
                </nav>
            </header>

            <div class="actions-row">
                <CreateDeckForm on_created=refresh />
                <ImportButton on_imported=refresh />
            </div>

            <section class="deck-list">
                {move || {
                    if loading.get() {
                        view! { <p class="loading">"Loading decks..."</p> }.into_any()
                    } else if let Some(e) = error.get() {
                        view! { <p class="text-error">"Error: " {e}</p> }.into_any()
                    } else {
                        let deck_list = decks.get();
                        if deck_list.is_empty() {
                            view! {
                                <div class="empty-state">
                                    <p>"No decks yet. Create your first deck above or import an Anki deck!"</p>
                                </div>
                            }.into_any()
                        } else {
                            view! { <DeckList decks=deck_list /> }.into_any()
                        }
                    }
                }}
            </section>
        </div>
    }
}

/// Create deck form args
#[derive(Serialize)]
struct CreateDeckArgs {
    name: String,
}

/// Form for creating a new deck
#[component]
fn CreateDeckForm(#[prop(into)] on_created: Callback<()>) -> impl IntoView {
    let (name, set_name) = signal(String::new());
    let (error, set_error) = signal(Option::<String>::None);
    let (loading, set_loading) = signal(false);

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();

        let name_value = name.get();
        if name_value.trim().is_empty() {
            set_error.set(Some("Deck name cannot be empty".to_string()));
            return;
        }

        set_loading.set(true);
        set_error.set(None);

        leptos::task::spawn_local(async move {
            let result = crate::invoke::invoke::<_, crate::types::Deck>(
                "create_deck",
                &CreateDeckArgs { name: name_value },
            )
            .await;

            set_loading.set(false);

            match result {
                Ok(_) => {
                    set_name.set(String::new());
                    on_created.run(());
                }
                Err(e) => {
                    set_error.set(Some(e));
                }
            }
        });
    };

    view! {
        <form class="create-deck-form" on:submit=submit>
            <div class="form-row">
                <input
                    type="text"
                    placeholder="New deck name..."
                    prop:value=move || name.get()
                    on:input=move |ev| set_name.set(event_target_value(&ev))
                    disabled=move || loading.get()
                />
                <button type="submit" class="btn btn-primary" disabled=move || loading.get()>
                    {move || if loading.get() { "Creating..." } else { "Create Deck" }}
                </button>
            </div>
            {move || error.get().map(|e| view! { <p class="text-error form-error">{e}</p> })}
        </form>
    }
}

/// Import result from backend
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct ImportResultResponse {
    deck_name: String,
    cards_imported: u32,
    media_imported: u32,
    notes_skipped: u32,
}

/// Import args
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportArgs {
    path: String,
    deck_name: Option<String>,
}

/// Dialog open options
#[derive(Serialize)]
struct OpenDialogOptions {
    multiple: bool,
    filters: Vec<DialogFilter>,
    title: String,
}

#[derive(Serialize)]
struct DialogFilter {
    name: String,
    extensions: Vec<String>,
}

/// Import Anki deck button
#[component]
fn ImportButton(#[prop(into)] on_imported: Callback<()>) -> impl IntoView {
    let (importing, set_importing) = signal(false);
    let (error, set_error) = signal(Option::<String>::None);
    let (success, set_success) = signal(Option::<String>::None);

    let handle_import = move |_| {
        set_importing.set(true);
        set_error.set(None);
        set_success.set(None);

        spawn_local(async move {
            // Open file dialog
            let options = OpenDialogOptions {
                multiple: false,
                filters: vec![DialogFilter {
                    name: "Anki Package".to_string(),
                    extensions: vec!["apkg".to_string()],
                }],
                title: "Select Anki Deck".to_string(),
            };

            let options_js = serde_wasm_bindgen::to_value(&options).unwrap();

            match open(options_js).await {
                Ok(path_js) => {
                    // path_js will be null if user cancelled
                    if path_js.is_null() {
                        set_importing.set(false);
                        return;
                    }

                    // Convert to string
                    let path: String = match serde_wasm_bindgen::from_value(path_js) {
                        Ok(p) => p,
                        Err(_) => {
                            set_importing.set(false);
                            set_error.set(Some("Failed to get file path".to_string()));
                            return;
                        }
                    };

                    // Call import command
                    let args = ImportArgs {
                        path,
                        deck_name: None,
                    };

                    match crate::invoke::invoke::<_, ImportResultResponse>(
                        "import_anki_deck",
                        &args,
                    )
                    .await
                    {
                        Ok(result) => {
                            let msg = format!(
                                "Imported {} cards to \"{}\"",
                                result.cards_imported, result.deck_name
                            );
                            if result.notes_skipped > 0 {
                                set_success.set(Some(format!(
                                    "{} ({} notes skipped)",
                                    msg, result.notes_skipped
                                )));
                            } else {
                                set_success.set(Some(msg));
                            }
                            on_imported.run(());
                        }
                        Err(e) => {
                            set_error.set(Some(e));
                        }
                    }
                }
                Err(e) => {
                    let error_msg = e
                        .as_string()
                        .unwrap_or_else(|| "Failed to open file dialog".to_string());
                    set_error.set(Some(error_msg));
                }
            }

            set_importing.set(false);
        });
    };

    view! {
        <div class="import-section">
            <button
                type="button"
                class="btn btn-secondary"
                disabled=move || importing.get()
                on:click=handle_import
            >
                {move || if importing.get() { "Importing..." } else { "Import Anki Deck" }}
            </button>
            {move || error.get().map(|e| view! { <p class="text-error">{e}</p> })}
            {move || success.get().map(|s| view! { <p class="text-success">{s}</p> })}
        </div>
    }
}

/// List of decks
#[component]
fn DeckList(decks: Vec<DeckWithCounts>) -> impl IntoView {
    view! {
        <div class="deck-items">
            <For
                each=move || decks.clone()
                key=|deck| deck.id.clone()
                let:deck
            >
                <DeckItem deck=deck />
            </For>
        </div>
    }
}

/// Single deck item
#[component]
fn DeckItem(deck: DeckWithCounts) -> impl IntoView {
    let due_count = deck.learning + deck.relearning + deck.review;
    let has_cards_to_study = due_count > 0 || deck.new > 0;
    let href = format!("/deck/{}", deck.id);

    view! {
        <a href=href class="deck-item">
            <div class="deck-info">
                <span class="deck-name">{deck.name.clone()}</span>
                <span class="deck-total">{deck.total} " cards"</span>
            </div>
            <div class="deck-stats">
                <Show when=move || has_cards_to_study>
                    <span class="stat stat-new">{deck.new}</span>
                    <span class="stat stat-learning">{deck.learning}</span>
                    <span class="stat stat-review">{due_count}</span>
                </Show>
                <Show when=move || !has_cards_to_study>
                    <span class="stat-done">"Done for today"</span>
                </Show>
            </div>
        </a>
    }
}
