//! Browser worker entry point for imgpipe.

use imgpipe::{
    Ctx, DecodeOptions, EncodeOptions, Encoders, Format, Limits, MemoryBudget, Pipeline, decode,
    overlay::FontRegistry,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn render(bytes: &[u8], pipeline: &str, format: &str) -> Result<Vec<u8>, String> {
    let pipeline: Pipeline = serde_json::from_str(pipeline).map_err(|e| e.to_string())?;
    let options = match format {
        "png" => EncodeOptions::new(Format::Png),
        "jpeg" => EncodeOptions::new(Format::Jpeg).quality(90),
        "webp" => EncodeOptions::new(Format::Webp).lossless(true),
        _ => return Err("Unsupported output format".into()),
    };

    let mut limits = Limits::default();
    limits.max_total_pixels = 32_000_000;
    limits.max_alloc = 256 << 20;
    let frames = decode(bytes, &DecodeOptions::default().with_limits(limits))
        .map_err(|e| format!("Cannot open image: {e}"))?;
    let mut fonts = FontRegistry::new();
    fonts
        .register(
            "anton",
            include_bytes!("../../../crates/imgpipe/tests/fonts/Anton-Regular.ttf").to_vec(),
        )
        .map_err(|e| e.to_string())?;
    fonts
        .register(
            "oswald",
            include_bytes!("../../../crates/imgpipe/tests/fonts/Oswald[wght].ttf").to_vec(),
        )
        .map_err(|e| e.to_string())?;
    let cx = Ctx::new()
        .with_limits(limits)
        .with_budget(MemoryBudget::bytes(512 << 20))
        .with_fonts(&fonts);
    let output = pipeline.run(frames, &cx).map_err(|e| match e {
        imgpipe::Error::Invalid(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; "),
        _ => e.to_string(),
    })?;
    Encoders::builtin()
        .encode(&output, &options)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    const IMAGE: &[u8] = include_bytes!("../../../crates/imgpipe/tests/golden/adjust.png");

    #[test]
    fn browser_formats_roundtrip_a_transformed_image() {
        let json = r#"{"version":1,"steps":[{"op":"crop","rect":[0,0,20,10]},{"op":"rotate","degrees":90}]}"#;
        for format in ["png", "jpeg", "webp"] {
            let bytes = render(IMAGE, json, format).unwrap();
            assert_eq!(
                imgpipe::decode::sniff(&bytes),
                Some(format.parse().unwrap())
            );
            let info = decode(&bytes, &DecodeOptions::default()).unwrap().info();
            assert_eq!((info.width, info.height), (10, 20));
        }
    }
}
