//! Decoding untrusted bytes: pure-Rust decoders, explicit limits, EXIF
//! orientation applied, colour profiles converted to sRGB.

use crate::MemoryBudget;
use crate::encode::Format;
use crate::error::{Error, Result};
#[cfg(feature = "gif")]
use crate::frame::Frame;
use crate::frame::Frames;
#[cfg(any(feature = "png", feature = "jpeg", feature = "webp", feature = "gif"))]
use crate::frame::Rgba8;
use image::ImageFormat;
#[cfg(any(feature = "png", feature = "jpeg", feature = "webp"))]
use image::{DynamicImage, ImageDecoder};
#[cfg(any(feature = "png", feature = "jpeg", feature = "webp"))]
use std::io::Cursor;

/// Hard size limits for untrusted images: checked by [`decode()`] before and
/// during decoding, and by [`Pipeline::validate`](crate::Pipeline::validate)
/// (through [`Ctx::limits`](crate::Ctx::limits)) for the input and every
/// step's output, so no step can grow an image past them.
///
/// Pass the same value to decoding, execution and encoding. Each stage's
/// size override falls back to `max_width` and `max_height` when unset.
///
/// `#[non_exhaustive]`: start from [`Limits::default`] and assign the fields
/// you want to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Limits {
    /// Optional [width, height] override for decoded images and pipeline inputs.
    pub max_decode_size: Option<[u32; 2]>,
    /// Optional [width, height] override for intermediate step outputs.
    pub max_frame_size: Option<[u32; 2]>,
    /// Optional [width, height] override for images passed to the encoder.
    pub max_encode_size: Option<[u32; 2]>,
    /// Maximum compressed image length, before format detection.
    pub max_input_bytes: u64,
    /// Maximum serialized pipeline file length, before parsing.
    pub max_pipeline_bytes: u64,
    /// Maximum steps in a pipeline file, including all output tails.
    pub max_steps: usize,
    /// Maximum number of output variants.
    pub max_variants: usize,
    /// Widest image accepted, px. [`decode()`] checks the stored size and,
    /// when it applies an EXIF quarter turn, the turned size too.
    pub max_width: u32,
    /// Tallest image accepted, px (checked like `max_width`).
    pub max_height: u32,
    /// Most animation frames accepted.
    pub max_frames: u32,
    /// Summed over all frames, not per frame.
    pub max_total_pixels: u64,
    /// Maximum bytes for decoder output in the source pixel format. Also
    /// passed to codecs that support an internal allocation limit. Codec
    /// scratch space and metadata are not uniformly bounded by this value.
    pub max_alloc: u64,
}

impl Limits {
    /// The largest side libwebp can encode (`WEBP_MAX_DIMENSION`), and the
    /// default `max_width`/`max_height`: images within the defaults can be
    /// encoded in every built-in format (JPEG allows 65 535, PNG more).
    pub const DEFAULT_MAX_SIDE: u32 = 16_383;

    pub(crate) fn for_size(mut self, size: Option<[u32; 2]>) -> Self {
        if let Some([width, height]) = size {
            self.max_width = width;
            self.max_height = height;
        }
        self
    }
}

impl Default for Limits {
    /// 16 383 × 16 383 px ([`DEFAULT_MAX_SIDE`](Self::DEFAULT_MAX_SIDE)), 500
    /// frames, 100 million pixels over all frames (400 MB of RGBA), 512 MiB
    /// of decoder allocations.
    fn default() -> Self {
        Self {
            max_decode_size: None,
            max_frame_size: None,
            max_encode_size: None,
            max_input_bytes: 256 << 20,
            max_pipeline_bytes: 1 << 20,
            max_steps: 1024,
            max_variants: 128,
            max_width: Self::DEFAULT_MAX_SIDE,
            max_height: Self::DEFAULT_MAX_SIDE,
            max_frames: 500,
            max_total_pixels: 100_000_000,
            max_alloc: 512 * 1024 * 1024,
        }
    }
}

/// How to decode; the default applies [`Limits::default`] and the EXIF
/// orientation. `#[non_exhaustive]`: start from [`DecodeOptions::default`]
/// and use the setters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodeOptions {
    /// Peak pixel bytes, including conversion, rotation and GIF compositing.
    pub budget: MemoryBudget,
    /// Size and memory limits.
    pub limits: Limits,
    /// Rotate/flip by the EXIF orientation tag (the tag itself is dropped).
    pub apply_orientation: bool,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        Self {
            budget: MemoryBudget::DEFAULT,
            limits: Limits::default(),
            apply_orientation: true,
        }
    }
}

impl DecodeOptions {
    /// Sets the pixel budget. Use the same budget as the pipeline's context.
    pub fn with_budget(mut self, budget: MemoryBudget) -> Self {
        self.budget = budget;
        self
    }

    #[cfg(any(feature = "png", feature = "jpeg", feature = "webp", feature = "gif"))]
    fn check_bytes(&self, source: u64, needed: u64) -> Result<()> {
        if source > self.limits.max_alloc {
            return Err(Error::Limit(format!(
                "decoder needs {source} bytes, limit is {}",
                self.limits.max_alloc
            )));
        }
        let budget = self.budget.effective();
        if needed > budget {
            return Err(Error::Budget { needed, budget });
        }
        Ok(())
    }

    /// Sets [`limits`](Self::limits).
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Sets [`apply_orientation`](Self::apply_orientation).
    pub fn with_apply_orientation(mut self, apply: bool) -> Self {
        self.apply_orientation = apply;
        self
    }
}

/// Detected container format of `bytes`, if it is one this build decodes.
pub fn sniff(bytes: &[u8]) -> Option<Format> {
    Some(match sniff_image(bytes)? {
        ImageFormat::Png => Format::Png,
        ImageFormat::Jpeg => Format::Jpeg,
        ImageFormat::WebP => Format::Webp,
        ImageFormat::Gif => Format::Gif,
        ImageFormat::Avif => Format::Avif,
        _ => return None,
    })
}

/// `image`'s view of the format, for the decoders; never public, so
/// imgpipe's API doesn't depend on the `image` crate's version.
fn sniff_image(bytes: &[u8]) -> Option<ImageFormat> {
    match image::guess_format(bytes).ok()? {
        ImageFormat::Png if cfg!(feature = "png") => Some(ImageFormat::Png),
        ImageFormat::Jpeg if cfg!(feature = "jpeg") => Some(ImageFormat::Jpeg),
        ImageFormat::WebP if cfg!(feature = "webp") => Some(ImageFormat::WebP),
        ImageFormat::Gif if cfg!(feature = "gif") => Some(ImageFormat::Gif),
        _ => None,
    }
}

/// Decodes a still image or an animation (GIF, when the `gif` feature is on).
///
/// GIF frame delays of 10 ms or less become **100 ms**, as browsers show
/// them ([`Frame::delay_ms`](crate::Frame::delay_ms) has the result).
pub fn decode(bytes: &[u8], opts: &DecodeOptions) -> Result<Frames> {
    if bytes.len() as u64 > opts.limits.max_input_bytes {
        return Err(Error::Limit(format!(
            "input exceeds {} bytes",
            opts.limits.max_input_bytes
        )));
    }
    let opts = &opts.with_limits(opts.limits.for_size(opts.limits.max_decode_size));
    check_size_frames(1, &opts.limits)?;
    match sniff_image(bytes) {
        #[cfg(feature = "png")]
        Some(ImageFormat::Png) => decode_still(
            image::codecs::png::PngDecoder::with_limits(
                Cursor::new(bytes),
                image_limits(&opts.limits),
            )
            .map_err(decode_err)?,
            opts,
        ),
        #[cfg(feature = "jpeg")]
        Some(ImageFormat::Jpeg) => decode_still(
            image::codecs::jpeg::JpegDecoder::new(Cursor::new(bytes)).map_err(decode_err)?,
            opts,
        ),
        #[cfg(feature = "webp")]
        Some(ImageFormat::WebP) => decode_still(
            image::codecs::webp::WebPDecoder::new(Cursor::new(bytes)).map_err(decode_err)?,
            opts,
        ),
        #[cfg(feature = "gif")]
        Some(ImageFormat::Gif) => decode_gif(bytes, opts),
        _ => Err(Error::Decode("unknown or unsupported image format".into())),
    }
}

fn check_size_frames(frames: u64, l: &Limits) -> Result<()> {
    if frames > u64::from(l.max_frames) {
        return Err(Error::Limit(format!("more than {} frames", l.max_frames)));
    }
    Ok(())
}

#[cfg(any(feature = "png", feature = "jpeg", feature = "webp"))]
fn image_limits(l: &Limits) -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(l.max_width);
    limits.max_image_height = Some(l.max_height);
    limits.max_alloc = Some(l.max_alloc);
    limits
}

#[cfg(any(feature = "png", feature = "jpeg", feature = "webp", feature = "gif"))]
fn check_size(w: u32, h: u32, frames: u64, l: &Limits) -> Result<()> {
    if w == 0 || h == 0 {
        return Err(Error::Decode("image has no pixels".into()));
    }
    if w > l.max_width || h > l.max_height {
        return Err(Error::Limit(format!(
            "{w}x{h} exceeds {}x{}",
            l.max_width, l.max_height
        )));
    }
    let total = (w as u64 * h as u64).saturating_mul(frames);
    if total > l.max_total_pixels {
        return Err(Error::Limit(format!(
            "{total} pixels exceed the limit of {}",
            l.max_total_pixels
        )));
    }
    Ok(())
}

#[cfg(any(feature = "png", feature = "jpeg", feature = "webp"))]
fn decode_still(mut decoder: impl ImageDecoder, opts: &DecodeOptions) -> Result<Frames> {
    use image::metadata::Orientation;
    decoder
        .set_limits(image_limits(&opts.limits))
        .map_err(decode_err)?;

    // Dimensions come from the header, before any pixel is allocated.
    let (w, h) = decoder.dimensions();
    check_size(w, h, 1, &opts.limits)?;
    let source = decoder.total_bytes();
    let rgba = (u64::from(w) * u64::from(h)).saturating_mul(4);
    let peak = if decoder.color_type() == image::ColorType::Rgba8 {
        rgba
    } else {
        source.saturating_add(rgba)
    };
    opts.check_bytes(source, peak)?;

    let orientation = if opts.apply_orientation {
        decoder.orientation().ok()
    } else {
        None
    };
    // The image that comes out is turned by the orientation: with a quarter
    // turn and asymmetric limits (e.g. 4000 x 2000), check that too.
    let turned = matches!(
        orientation,
        Some(
            Orientation::Rotate90
                | Orientation::Rotate270
                | Orientation::Rotate90FlipH
                | Orientation::Rotate270FlipH
        )
    );
    if turned {
        check_size(h, w, 1, &opts.limits)?;
        opts.check_bytes(source, rgba.saturating_mul(2))?;
    }
    let icc = decoder.icc_profile().ok().flatten();
    let image = DynamicImage::from_decoder(decoder).map_err(decode_err)?;
    // 16-bit and float sources become 8-bit here, before the orientation, so
    // a rotation copies 4 bytes per pixel, not up to 16.
    let mut image = DynamicImage::ImageRgba8(image.into_rgba8());
    if let Some(o) = orientation {
        image.apply_orientation(o);
    }
    let mut rgba = image.into_rgba8();
    if let Some(icc) = icc {
        to_srgb(&icc, rgba.as_mut());
    }
    let (w, h) = rgba.dimensions();
    Ok(Frames::still(
        Rgba8::from_raw(w, h, rgba.into_raw()).ok_or_else(sized)?,
    ))
}

#[cfg(any(feature = "png", feature = "jpeg", feature = "webp"))]
/// Pixels converted per [`to_srgb`] chunk: 16 KiB of RGBA scratch.
const PROFILE_CHUNK: usize = 4096;

/// Converts RGBA pixels described by an ICC profile to sRGB in place, in
/// chunks (no copy of the image). RGB profiles convert colour; grey
/// profiles convert the grey level (taken from the red channel, which
/// equals the others in a decoded grey image) to sRGB, keeping alpha.
///
/// Any other profile (e.g. CMYK, whose pixels the JPEG decoder has already
/// converted naively), and any profile moxcms cannot read or build a
/// transform from (truncated, missing tags, an unsupported connection
/// space), leaves the pixels as they are: they are treated as sRGB, as
/// browsers treat a broken profile, rather than making the image
/// undecodable.
#[cfg(any(feature = "png", feature = "jpeg", feature = "webp"))]
fn to_srgb(icc: &[u8], rgba: &mut [u8]) {
    use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
    let Ok(src) = ColorProfile::new_from_slice(icc) else {
        return;
    };
    let dst = ColorProfile::new_srgb();
    let options = TransformOptions::default();
    match src.color_space {
        DataColorSpace::Rgb => {
            let Ok(t) = src.create_transform_8bit(Layout::Rgba, &dst, Layout::Rgba, options) else {
                return;
            };
            let mut scratch = [0u8; PROFILE_CHUNK * 4];
            for chunk in rgba.chunks_mut(PROFILE_CHUNK * 4) {
                let src = &mut scratch[..chunk.len()];
                src.copy_from_slice(chunk);
                if t.transform(src, chunk).is_err() {
                    // Only on a length mismatch, which the chunking rules out.
                    chunk.copy_from_slice(src);
                }
            }
        }
        DataColorSpace::Gray => {
            let Ok(t) = src.create_transform_8bit(Layout::Gray, &dst, Layout::Rgb, options) else {
                return;
            };
            let mut grey = [0u8; PROFILE_CHUNK];
            let mut rgb = [0u8; PROFILE_CHUNK * 3];
            for chunk in rgba.chunks_mut(PROFILE_CHUNK * 4) {
                let px = chunk.as_chunks_mut::<4>().0;
                let (grey, rgb) = (&mut grey[..px.len()], &mut rgb[..px.len() * 3]);
                for (g, p) in grey.iter_mut().zip(px.iter()) {
                    *g = p[0];
                }
                if t.transform(grey, rgb).is_ok() {
                    for (p, c) in px.iter_mut().zip(rgb.as_chunks::<3>().0) {
                        p[..3].copy_from_slice(c);
                    }
                }
            }
        }
        _ => {}
    }
}

#[cfg(feature = "gif")]
fn decode_gif(bytes: &[u8], opts: &DecodeOptions) -> Result<Frames> {
    use gif::{DisposalMethod, MemoryLimit};
    let err = |e: gif::DecodingError| Error::Decode(e.to_string());
    let mut config = gif::DecodeOptions::new();
    let limit =
        std::num::NonZeroU64::new(opts.limits.max_alloc.min(opts.budget.effective()).max(1))
            .unwrap();
    config.set_memory_limit(MemoryLimit::Bytes(limit));
    let mut decoder = config.read_info(bytes).map_err(err)?;
    let (w, h) = (u32::from(decoder.width()), u32::from(decoder.height()));
    check_size(w, h, 1, &opts.limits)?;
    let screen = u64::from(w) * u64::from(h) * 4;
    let mut canvas = None;
    let mut frames = Vec::new();
    while let Some(info) = decoder.next_frame_info().map_err(err)? {
        let count = frames.len() as u64 + 1;
        check_size_frames(count, &opts.limits)?;
        check_size(w, h, count, &opts.limits)?;
        let (x, y, fw, fh) = (
            u32::from(info.left),
            u32::from(info.top),
            u32::from(info.width),
            u32::from(info.height),
        );
        if fw == 0 || fh == 0 || x + fw > w || y + fh > h {
            return Err(Error::Decode("GIF frame outside logical screen".into()));
        }
        let indices = u64::from(fw) * u64::from(fh);
        // Retained output frames, one compositing canvas and indexed input.
        opts.check_bytes(
            screen + indices,
            screen.saturating_mul(count + 1).saturating_add(indices),
        )?;
        let (transparent, disposal, ms) =
            (info.transparent, info.dispose, u32::from(info.delay) * 10);
        let mut pixels = vec![0; indices as usize];
        decoder.read_into_buffer(&mut pixels).map_err(err)?;
        let palette = decoder.palette().map_err(err)?;
        let canvas = canvas.get_or_insert_with(|| Rgba8::new(w, h));
        let mut image = canvas.clone();
        for (i, index) in pixels.into_iter().enumerate() {
            if Some(index) == transparent {
                continue;
            }
            let start = usize::from(index) * 3;
            let rgb = palette
                .get(start..start + 3)
                .ok_or_else(|| Error::Decode("invalid GIF palette index".into()))?;
            image.set_pixel(
                x + i as u32 % fw,
                y + i as u32 / fw,
                [rgb[0], rgb[1], rgb[2], 255],
            );
        }
        match disposal {
            DisposalMethod::Previous => (),
            DisposalMethod::Background => {
                for row in y..y + fh {
                    let start = (row as usize * w as usize + x as usize) * 4;
                    canvas.data_mut()[start..start + fw as usize * 4].fill(0);
                }
            }
            _ => canvas.data_mut().copy_from_slice(image.data()),
        }
        // Browsers show delays of 10 ms or less as 100 ms.
        let delay_ms = if ms <= 10 { 100 } else { ms };
        frames.push(Frame { image, delay_ms });
    }
    if frames.is_empty() {
        return Err(Error::Decode("GIF has no frames".into()));
    }
    Frames::new(frames, None).map_err(|e| Error::Decode(e.to_string()))
}

/// The decoder returned a buffer that does not match its dimensions.
#[cfg(any(feature = "png", feature = "jpeg", feature = "webp"))]
fn sized() -> Error {
    Error::Decode("decoder returned a wrong-sized buffer".into())
}

#[cfg(any(feature = "png", feature = "jpeg", feature = "webp"))]
fn decode_err(e: image::ImageError) -> Error {
    match e {
        image::ImageError::Limits(l) => Error::Limit(l.to_string()),
        other => Error::Decode(other.to_string()),
    }
}
