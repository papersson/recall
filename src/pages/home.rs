//! Home page - deck list

use crate::invoke::invoke_no_args;
use crate::types::DeckWithCounts;
use leptos::prelude::*;
use serde::Serialize;
use wasm_bindgen_futures::spawn_local;

/// Home page showing list of decks
#[component]
pub fn HomePage() -> impl IntoView {
    let (decks, set_decks) = signal(Vec::<DeckWithCounts>::new());
    let (loading, set_loading) = signal(true);
    let (error, set_error) = signal(Option::<String>::None);

    // Load decks on mount
    let load_decks = {
        let set_decks = set_decks;
        let set_loading = set_loading;
        let set_error = set_error;
        move || {
            let set_decks = set_decks;
            let set_loading = set_loading;
            let set_error = set_error;
            spawn_local(async move {
                match invoke_no_args::<Vec<DeckWithCounts>>("get_decks").await {
                    Ok(d) => set_decks.set(d),
                    Err(e) => set_error.set(Some(e)),
                }
                set_loading.set(false);
            });
        }
    };

    // Trigger initial load
    load_decks();

    let refresh = load_decks;

    view! {
        <div class="home-page">
            <header class="header">
                <h1>"Recall"</h1>
            </header>

            <CreateDeckForm on_created=refresh />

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
                                    <p>"No decks yet. Create your first deck above!"</p>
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
