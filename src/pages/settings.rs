//! Settings page

use leptos::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "localStorage"], js_name = getItem)]
    fn local_storage_get(key: &str) -> Option<String>;

    #[wasm_bindgen(js_namespace = ["window", "localStorage"], js_name = setItem)]
    fn local_storage_set(key: &str, value: &str);

    #[wasm_bindgen(js_namespace = ["document", "documentElement"], js_name = setAttribute)]
    fn set_document_attribute(name: &str, value: &str);

    #[wasm_bindgen(js_namespace = ["document", "documentElement"], js_name = removeAttribute)]
    fn remove_document_attribute(name: &str);
}

const THEME_KEY: &str = "recall-theme";

/// Get current theme from localStorage
fn get_stored_theme() -> String {
    local_storage_get(THEME_KEY).unwrap_or_else(|| "dark".to_string())
}

/// Apply theme to document
fn apply_theme(theme: &str) {
    if theme == "light" {
        set_document_attribute("data-theme", "light");
    } else {
        remove_document_attribute("data-theme");
    }
}

/// Save theme to localStorage
fn save_theme(theme: &str) {
    local_storage_set(THEME_KEY, theme);
}

/// Settings page
#[component]
pub fn SettingsPage() -> impl IntoView {
    // Initialize theme from localStorage
    let initial_theme = get_stored_theme();
    apply_theme(&initial_theme);

    let (theme, set_theme) = signal(initial_theme);

    let set_dark = move |_| {
        set_theme.set("dark".to_string());
        apply_theme("dark");
        save_theme("dark");
    };

    let set_light = move |_| {
        set_theme.set("light".to_string());
        apply_theme("light");
        save_theme("light");
    };

    view! {
        <div class="settings-page">
            <header class="header">
                <a href="/" class="back-link">"← Back"</a>
                <h1>"Settings"</h1>
            </header>

            <section class="settings-content">
                // Appearance section
                <div class="settings-section">
                    <h2>"Appearance"</h2>
                    <div class="setting-row">
                        <div>
                            <div class="setting-label">"Theme"</div>
                            <div class="setting-description">"Choose your preferred color scheme"</div>
                        </div>
                        <div class="theme-toggle">
                            <button
                                type="button"
                                class=move || {
                                    if theme.get() == "dark" {
                                        "theme-option active"
                                    } else {
                                        "theme-option"
                                    }
                                }
                                on:click=set_dark
                            >
                                "Dark"
                            </button>
                            <button
                                type="button"
                                class=move || {
                                    if theme.get() == "light" {
                                        "theme-option active"
                                    } else {
                                        "theme-option"
                                    }
                                }
                                on:click=set_light
                            >
                                "Light"
                            </button>
                        </div>
                    </div>
                </div>

                // About section
                <div class="settings-section">
                    <h2>"About"</h2>
                    <div class="setting-row">
                        <div>
                            <div class="setting-label">"Recall"</div>
                            <div class="setting-description">"Modern spaced repetition for language learning"</div>
                        </div>
                        <span class="text-secondary">"v0.1.0"</span>
                    </div>
                </div>
            </section>
        </div>
    }
}
