//! Recall UI - Leptos frontend

#![allow(non_snake_case)]

pub mod app;
pub mod components;
pub mod invoke;
pub mod pages;
pub mod types;

use leptos::prelude::*;
use wasm_bindgen::prelude::*;

/// WASM entry point
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    mount_to_body(app::App);
}
