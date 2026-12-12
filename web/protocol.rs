//! Structured-clone messages shared by the UI and worker WASM modules.
//! Preserve browser objects directly; never serialize image bytes through JSON.
use js_sys::Uint8ClampedArray;
use serde::{Deserialize, Serialize};
use web_sys::Blob;

#[derive(Serialize, Deserialize)]
pub enum Request {
    Render {
        #[serde(with = "serde_wasm_bindgen::preserve")]
        source: Blob,
        pipeline: String,
        format: String,
    },
    Text(String),
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Pixels {
        bounds: [u32; 4],
        #[serde(with = "serde_wasm_bindgen::preserve")]
        rgba: Uint8ClampedArray,
    },
    Empty,
    Output {
        width: u32,
        height: u32,
        #[serde(with = "serde_wasm_bindgen::preserve")]
        blob: Blob,
    },
    Error(String),
}
