//! Tauri IPC invoke wrapper for WASM

use serde::{de::DeserializeOwned, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
    async fn tauri_invoke(cmd: &str, args: JsValue) -> JsValue;
}

/// Invoke a Tauri command with typed arguments and response
pub async fn invoke<A, R>(cmd: &str, args: &A) -> Result<R, String>
where
    A: Serialize,
    R: DeserializeOwned,
{
    let args = serde_wasm_bindgen::to_value(args).map_err(|e| e.to_string())?;
    let result = tauri_invoke(cmd, args).await;
    serde_wasm_bindgen::from_value(result).map_err(|e| e.to_string())
}

/// Invoke a Tauri command with no arguments
pub async fn invoke_no_args<R>(cmd: &str) -> Result<R, String>
where
    R: DeserializeOwned,
{
    let args = serde_wasm_bindgen::to_value(&serde_json::Value::Object(Default::default()))
        .map_err(|e| e.to_string())?;
    let result = tauri_invoke(cmd, args).await;
    serde_wasm_bindgen::from_value(result).map_err(|e| e.to_string())
}
