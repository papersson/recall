//! Tauri IPC invoke wrapper for WASM

use serde::{de::DeserializeOwned, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch, js_name = invoke)]
    async fn tauri_invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

/// Invoke a Tauri command with typed arguments and response
pub async fn invoke<A, R>(cmd: &str, args: &A) -> Result<R, String>
where
    A: Serialize,
    R: DeserializeOwned,
{
    let args = serde_wasm_bindgen::to_value(args).map_err(|e| e.to_string())?;

    match tauri_invoke(cmd, args).await {
        Ok(result) => serde_wasm_bindgen::from_value(result).map_err(|e| e.to_string()),
        Err(err) => {
            // Convert JS error to string
            let err_str = err
                .as_string()
                .or_else(|| {
                    js_sys::Reflect::get(&err, &JsValue::from_str("message"))
                        .ok()
                        .and_then(|v| v.as_string())
                })
                .unwrap_or_else(|| format!("{:?}", err));
            Err(err_str)
        }
    }
}

/// Invoke a Tauri command with no arguments
pub async fn invoke_no_args<R>(cmd: &str) -> Result<R, String>
where
    R: DeserializeOwned,
{
    let args = serde_wasm_bindgen::to_value(&serde_json::Value::Object(Default::default()))
        .map_err(|e| e.to_string())?;

    match tauri_invoke(cmd, args).await {
        Ok(result) => serde_wasm_bindgen::from_value(result).map_err(|e| e.to_string()),
        Err(err) => {
            let err_str = err
                .as_string()
                .or_else(|| {
                    js_sys::Reflect::get(&err, &JsValue::from_str("message"))
                        .ok()
                        .and_then(|v| v.as_string())
                })
                .unwrap_or_else(|| format!("{:?}", err));
            Err(err_str)
        }
    }
}
