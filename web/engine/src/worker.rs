use crate::{
    Rendered, Renderer,
    protocol::{Reply, Request},
};
use js_sys::{Array, Uint8Array, Uint8ClampedArray};
use wasm_bindgen::prelude::*;
use web_sys::{Blob, BlobPropertyBag, FileReaderSync, MessagePort};

/// Each worker lives for one source. Requests run synchronously on the worker,
/// so a text layer always sees the most recent prefix frame.
#[derive(Default)]
#[wasm_bindgen]
pub struct Engine {
    renderer: Option<Renderer>,
    frame: Option<(String, Rendered)>,
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle(&mut self, data: JsValue, port: &MessagePort) -> Result<(), JsValue> {
        match serde_wasm_bindgen::from_value(data)? {
            Request::Text(json) => {
                let Some((_, frame)) = &self.frame else {
                    return Err("Missing text input".into());
                };
                let renderer = self.renderer.as_mut().expect("frame belongs to a renderer");
                match renderer.text_layer(frame, &json)? {
                    Some(layer) => pixels(port, layer.bounds(), &layer.pixels()),
                    None => send(port, Reply::Empty),
                }
            }
            Request::Render {
                source,
                pipeline,
                format,
            } => {
                if self.renderer.is_none() {
                    let buffer = FileReaderSync::new()?.read_as_array_buffer(&source)?;
                    self.renderer = Some(Renderer::new(Uint8Array::new(&buffer).to_vec()));
                }
                let renderer = self.renderer.as_mut().unwrap();
                if self
                    .frame
                    .as_ref()
                    .is_none_or(|(last, _)| last != &pipeline)
                {
                    self.frame = None;
                    let frame = renderer.render(&pipeline)?;
                    self.frame = Some((pipeline, frame));
                }
                let (_, frame) = self.frame.as_ref().unwrap();
                let (width, height) = (frame.width(), frame.height());
                // Show lossless previews before encoding, bounding extra canvas memory.
                if format == "canvas"
                    || (format != "jpeg" && u64::from(width) * u64::from(height) <= 8_000_000)
                {
                    pixels(port, [0, 0, width, height], frame.0.first().data())?;
                    if format == "canvas" {
                        return Ok(());
                    }
                }
                let bytes = renderer.encode(frame, &format)?;
                let options = BlobPropertyBag::new();
                options.set_type(&format!("image/{format}"));
                let parts = Array::of1(&Uint8Array::from(bytes.as_slice()));
                let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
                send(
                    port,
                    Reply::Output {
                        width,
                        height,
                        blob,
                    },
                )
            }
        }
    }
}

fn send(port: &MessagePort, reply: Reply) -> Result<(), JsValue> {
    port.post_message(&serde_wasm_bindgen::to_value(&reply)?)
}

fn pixels(port: &MessagePort, bounds: [u32; 4], bytes: &[u8]) -> Result<(), JsValue> {
    let rgba = Uint8ClampedArray::from(bytes);
    let transfer = Array::of1(&rgba.buffer());
    let message = serde_wasm_bindgen::to_value(&Reply::Pixels { bounds, rgba })?;
    port.post_message_with_transferable(&message, &transfer)
}
