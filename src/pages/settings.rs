//! Settings page

use leptos::prelude::*;

/// Settings page
#[component]
pub fn SettingsPage() -> impl IntoView {
    view! {
        <div class="settings-page">
            <header class="header">
                <a href="/" class="back-link">"← Back"</a>
                <h1>"Settings"</h1>
            </header>
            <section class="settings-content">
                <p>"Settings will go here"</p>
            </section>
        </div>
    }
}
