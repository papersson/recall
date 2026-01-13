//! WASM entry point for Recall UI

use leptos::prelude::*;
use recall_ui::app::App;

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}
