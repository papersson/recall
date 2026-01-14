//! Recall UI - Leptos frontend

#![allow(non_snake_case)]

pub mod app;
pub mod components;
pub mod invoke;
pub mod pages;
pub mod types;

use leptos::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "localStorage"], js_name = getItem)]
    fn local_storage_get(key: &str) -> Option<String>;

    #[wasm_bindgen(js_namespace = ["document", "documentElement"], js_name = setAttribute)]
    fn set_document_attribute(name: &str, value: &str);
}

/// Apply saved theme on app load
fn init_theme() {
    if let Some(theme) = local_storage_get("recall-theme") {
        if theme == "light" {
            set_document_attribute("data-theme", "light");
        }
    }
}

/// WASM entry point
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    init_theme();
    mount_to_body(app::App);
}
