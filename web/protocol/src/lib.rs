//! Structured-clone messages shared by the UI and worker WASM modules.
//! Preserve browser objects directly; never serialize image bytes through JSON.

use js_sys::Uint8ClampedArray;
use serde::{Deserialize, Serialize};
use web_sys::Blob;

pub fn image_limits() -> imgpipe::Limits {
    let mut limits = imgpipe::Limits::default();
    limits.max_input_bytes = 32 << 20;
    limits.max_total_pixels = 32_000_000;
    limits.max_alloc = 256 << 20;
    limits
}

#[derive(Serialize, Deserialize)]
pub enum Request {
    Render {
        #[serde(with = "serde_wasm_bindgen::preserve")]
        source: Blob,
        pipeline: String,
        format: String,
    },
    // Text layout depends only on the dialog's input dimensions, not its pixels.
    Text {
        json: String,
        size: [u32; 2],
    },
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
