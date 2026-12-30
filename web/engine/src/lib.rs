//! Browser worker entry point for imgpipe.

mod cache;
mod worker;

use cache::Cache;
use imgpipe::{
    Ctx, DecodeOptions, EncodeOptions, Encoders, Format, Frames, MemoryBudget, Operation, Pipeline,
    Step, decode,
    overlay::{FontRegistry, RasterizedText, TextBox, TextRenderer, interpolate},
};
use std::rc::Rc;

/// A renderer owns exactly one source. Replacing it drops all checkpoints.
pub struct Renderer {
    bytes: Vec<u8>,
    cache: Cache,
    fonts: Option<FontRegistry>,
    text: TextRenderer,
}

impl Renderer {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            cache: Cache::new(64 << 20),
            fonts: None,
            text: TextRenderer::new(),
        }
    }

    pub fn render(&mut self, pipeline: &str) -> Result<Rendered, String> {
        let pipeline =
            Rc::new(serde_json::from_str::<Pipeline>(pipeline).map_err(|e| e.to_string())?);
        let limits = imgpipe_protocol::image_limits();
        let budget = MemoryBudget::bytes(512 << 20);
        let (input, start, mut frames) = if let Some(hit) = self.cache.longest(&pipeline.steps) {
            if hit.count == pipeline.steps.len() {
                return Ok(Rendered(hit.frames.clone()));
            }
            (hit.input, hit.count, hit.frames.clone())
        } else {
            let decoded = decode(
                &self.bytes,
                &DecodeOptions::default()
                    .with_limits(limits)
                    .with_budget(budget),
            )
            .map_err(|e| format!("Cannot open image: {e}"))?;
            let input = decoded.info();
            let frames = Rc::new(decoded);
            self.cache.insert(input, &pipeline, 0, &frames);
            (input, 0, frames)
        };

        // Validate the entire plan against the original dimensions, even when a
        // cached trim has already narrowed them. Keep the original step indices.
        let plan = pipeline.validate(&input, &limits).map_err(|errors| {
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        if plan.peak_bytes > budget.effective() {
            return Err(imgpipe::Error::Budget {
                needed: plan.peak_bytes,
                budget: budget.effective(),
            }
            .to_string());
        }
        let mut cx = Ctx::new().with_limits(limits).with_budget(budget);
        if pipeline.steps[start..]
            .iter()
            .any(|s| matches!(s, Step::Text(_)))
        {
            cx = cx.with_fonts(load_fonts(&mut self.fonts)?);
        }
        for (index, step) in pipeline.steps.iter().enumerate().skip(start) {
            // An in-place operation must never mutate a retained checkpoint.
            let output = step
                .apply(Rc::unwrap_or_clone(frames), &cx)
                .map_err(|source| {
                    imgpipe::Error::Step {
                        index,
                        op: step.op(),
                        source,
                    }
                    .to_string()
                })?;
            frames = Rc::new(output);
            self.cache.insert(input, &pipeline, index + 1, &frames);
        }
        Ok(Rendered(frames))
    }

    /// Only rasterize the changed box. Its layout uses the same aspect ratio,
    /// font stack and interpolation as a full text step.
    pub fn text_layer(
        &mut self,
        [width, height]: [u32; 2],
        json: &str,
    ) -> Result<Option<TextLayer>, String> {
        let mut b: TextBox = serde_json::from_str(json).map_err(|e| e.to_string())?;
        b.text = interpolate(
            &b.text,
            &std::collections::BTreeMap::<String, String>::new(),
        );
        let fonts = load_fonts(&mut self.fonts)?;
        let aspect = width as f32 / height as f32;
        let layout = self
            .text
            .layout(&b, fonts, aspect)
            .map_err(|e| e.to_string())?;
        Ok(self
            .text
            .rasterize(&b, &layout, fonts, aspect, height)
            .map(TextLayer))
    }

    pub fn encode(&mut self, rendered: &Rendered, format: &str) -> Result<Vec<u8>, String> {
        let options = match format {
            "png" => EncodeOptions::new(Format::Png),
            "jpeg" => EncodeOptions::new(Format::Jpeg).quality(90),
            "webp" => EncodeOptions::new(Format::Webp).lossless(true),
            _ => return Err("Unsupported output format".into()),
        };
        if let Some(bytes) = self.cache.encoded(&rendered.0, options.format) {
            return Ok(bytes.to_vec());
        }
        let bytes = Encoders::builtin()
            .encode_with_limits(&rendered.0, &options, &imgpipe_protocol::image_limits())
            .map_err(|e| e.to_string())?;
        self.cache
            .remember_encoding(&rendered.0, options.format, &bytes);
        Ok(bytes)
    }
}

fn load_fonts(slot: &mut Option<FontRegistry>) -> Result<&FontRegistry, String> {
    if let Some(fonts) = slot {
        return Ok(fonts);
    }
    let mut fonts = FontRegistry::new();
    fonts
        .register("anton", include_bytes!("../../fonts/anton.ttf").to_vec())
        .map_err(|e| e.to_string())?;
    fonts
        .register("oswald", include_bytes!("../../fonts/oswald.ttf").to_vec())
        .map_err(|e| e.to_string())?;
    Ok(slot.insert(fonts))
}

pub struct TextLayer(RasterizedText);

impl TextLayer {
    pub fn bounds(&self) -> [u32; 4] {
        let r = self.0.rect;
        [r.x, r.y, r.width, r.height]
    }

    pub fn pixels(self) -> Vec<u8> {
        self.0.rgba
    }
}

/// Keep one transformed frame in the worker, independent of the download format.
pub struct Rendered(Rc<Frames>);

impl Rendered {
    pub fn width(&self) -> u32 {
        self.0.first().width()
    }
    pub fn height(&self) -> u32 {
        self.0.first().height()
    }

    pub fn pixels(&self) -> Vec<u8> {
        self.0.first().data().to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const IMAGE: &[u8] = include_bytes!("../../../crates/imgpipe/tests/golden/adjust.png");

    #[test]
    fn bundled_faces_cover_multilingual_text_without_fallback() {
        let mut slot = None;
        let fonts = load_fonts(&mut slot).unwrap();
        let samples = [("anton", "Árvíztűrő Việt"), ("oswald", "Őrült Привіт Việt")];
        for (id, text) in samples {
            let b = TextBox::new(
                [0.0, 0.0, 1.0, 1.0],
                text,
                [id],
                imgpipe::overlay::FontSize::Fixed(0.05),
            );
            let layout = TextRenderer::new().layout(&b, fonts, 1.0).unwrap();
            assert!(layout.missing.is_empty(), "{id}: {:?}", layout.missing);
        }
    }

    #[test]
    fn toggling_and_editing_reuse_only_matching_prefixes() {
        let mut renderer = Renderer::new(IMAGE.to_vec());
        let crop = r#"{"op":"crop","rect":[1,1,20,10]}"#;
        let off = format!(r#"{{"version":1,"steps":[{crop}]}}"#);
        let on = format!(r#"{{"version":1,"steps":[{crop},{{"op":"adjust","brightness":0.6}}]}}"#);
        let edited = on.replace("0.6", "0.9");
        let initial = renderer.render(&on).unwrap();
        let png = renderer.encode(&initial, "png").unwrap();

        let pipeline: Pipeline = serde_json::from_str(&edited).unwrap();
        assert_eq!(renderer.cache.longest(&pipeline.steps).unwrap().count, 1);
        for json in [&off, &edited, &on] {
            let result = renderer.render(json).unwrap();
            let pipeline: Pipeline = serde_json::from_str(json).unwrap();
            let original = decode(IMAGE, &DecodeOptions::default()).unwrap();
            let expected = pipeline.run(original, &Ctx::new()).unwrap();
            assert_eq!(result.pixels(), expected.first().data());
        }
        let restored = renderer.render(&on).unwrap();
        assert!(Rc::ptr_eq(&initial.0, &restored.0));
        assert_eq!(
            renderer.cache.encoded(&restored.0, Format::Png),
            Some(png.as_slice())
        );
        assert!(renderer.cache.encoded(&restored.0, Format::Jpeg).is_none());
    }

    #[test]
    fn eviction_accounts_for_encoded_bytes_and_recent_hits() {
        let mut renderer = Renderer::new(IMAGE.to_vec());
        // Two 10 × 10 RGBA checkpoints fit, but the original does not.
        renderer.cache = Cache::new(800);
        let crop = |x| format!(r#"{{"version":1,"steps":[{{"op":"crop","rect":[{x},0,10,10]}}]}}"#);
        let a = renderer.render(&crop(0)).unwrap();
        let b = renderer.render(&crop(1)).unwrap();
        renderer.render(&crop(0)).unwrap();
        renderer.render(&crop(2)).unwrap();
        assert!(Rc::ptr_eq(&renderer.render(&crop(0)).unwrap().0, &a.0));
        assert!(!Rc::ptr_eq(&renderer.render(&crop(1)).unwrap().0, &b.0));
        renderer.render(&crop(0)).unwrap();
        renderer.cache.remember_encoding(&a.0, Format::Png, &[0; 1]);
        let other: Pipeline = serde_json::from_str(&crop(1)).unwrap();
        assert!(renderer.cache.longest(&other.steps).is_none());
        renderer.render(r#"{"version":1,"steps":[]}"#).unwrap();
        assert!(Rc::ptr_eq(&renderer.render(&crop(0)).unwrap().0, &a.0));
    }

    #[test]
    fn cached_prefix_does_not_bypass_validation() {
        let mut renderer = Renderer::new(IMAGE.to_vec());
        renderer
            .render(r#"{"version":1,"steps":[{"op":"rotate","degrees":90}]}"#)
            .unwrap();
        let bad =
            r#"{"version":1,"steps":[{"op":"rotate","degrees":90},{"op":"rotate","degrees":45}]}"#;
        assert!(
            renderer
                .render(bad)
                .err()
                .unwrap()
                .contains("step 1 (rotate)")
        );
    }

    #[test]
    fn browser_formats_roundtrip_a_transformed_image() {
        let json = r#"{"version":1,"steps":[{"op":"crop","rect":[0,0,20,10]},{"op":"rotate","degrees":90}]}"#;
        let mut renderer = Renderer::new(IMAGE.to_vec());
        let rendered = renderer.render(json).unwrap();
        for format in ["png", "jpeg", "webp"] {
            let bytes = renderer.encode(&rendered, format).unwrap();
            assert_eq!(
                imgpipe::decode::sniff(&bytes),
                Some(format.parse().unwrap())
            );
            let decoded = decode(&bytes, &DecodeOptions::default()).unwrap();
            let info = decoded.info();
            assert_eq!((info.width, info.height), (10, 20));
            if format != "jpeg" {
                assert_eq!(decoded.first().data(), rendered.pixels());
            }
        }
    }
}
