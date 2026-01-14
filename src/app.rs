//! Main application component

use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;

use crate::pages::{DeckPage, HomePage, ReviewPage, SettingsPage, StatsPage};

/// Main application component
#[component]
pub fn App() -> impl IntoView {
    view! {
        <Router>
            <main class="app">
                <Routes fallback=|| view! { <p>"Page not found"</p> }>
                    <Route path=path!("/") view=HomePage />
                    <Route path=path!("/deck/:id") view=DeckPage />
                    <Route path=path!("/review/:id") view=ReviewPage />
                    <Route path=path!("/settings") view=SettingsPage />
                    <Route path=path!("/stats") view=StatsPage />
                </Routes>
            </main>
        </Router>
    }
}
