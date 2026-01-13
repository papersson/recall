//! Review session page

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;

/// Review session page
#[component]
pub fn ReviewPage() -> impl IntoView {
    let params = use_params_map();
    let deck_id = move || params.read().get("id").unwrap_or_default();

    view! {
        <div class="review-page">
            <header class="header">
                <a href="/" class="back-link">"← Exit"</a>
                <h1>"Review"</h1>
            </header>
            <section class="review-content">
                <p>"Reviewing deck: " {deck_id}</p>
            </section>
        </div>
    }
}
