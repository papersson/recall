//! Deck detail page

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;

/// Deck detail page showing cards
#[component]
pub fn DeckPage() -> impl IntoView {
    let params = use_params_map();
    let deck_id = move || params.read().get("id").unwrap_or_default();

    view! {
        <div class="deck-page">
            <header class="header">
                <a href="/" class="back-link">"← Back"</a>
                <h1>"Deck"</h1>
            </header>
            <section class="deck-content">
                <p>"Deck ID: " {deck_id}</p>
            </section>
        </div>
    }
}
