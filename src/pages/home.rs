//! Home page - deck list

use leptos::prelude::*;

/// Home page showing list of decks
#[component]
pub fn HomePage() -> impl IntoView {
    view! {
        <div class="home-page">
            <header class="header">
                <h1>"Recall"</h1>
            </header>
            <section class="deck-list">
                <p>"Loading decks..."</p>
            </section>
        </div>
    }
}
