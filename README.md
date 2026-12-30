# imgpipe

[![CI](https://img.shields.io/github/actions/workflow/status/sagikazarmark/imgpipe/ci.yaml?style=flat-square&label=CI)](https://github.com/sagikazarmark/imgpipe/actions/workflows/ci.yaml)
[![OpenSSF Scorecard](https://api.securityscorecards.dev/projects/github.com/sagikazarmark/imgpipe/badge?style=flat-square)](https://securityscorecards.dev/viewer/?uri=github.com/sagikazarmark/imgpipe)
[![crates.io](https://img.shields.io/crates/v/imgpipe?style=flat-square)](https://crates.io/crates/imgpipe)
[![docs.rs](https://img.shields.io/docsrs/imgpipe?style=flat-square)](https://docs.rs/imgpipe)
[![Rust version](https://img.shields.io/crates/msrv/imgpipe?style=flat-square)](https://crates.io/crates/imgpipe)

**Build an image pipeline once and run it in Rust, on the command line or in the browser.**

Describe an ordered list of steps in TOML or JSON. Preview the result in the
editor, then use the same JSON file to process a directory of images with the CLI.

[Live demo](https://imgpipe.skm.tools) · [Examples](crates/imgpipe/examples/) · [Documentation](crates/imgpipe/README.md) · [API reference](https://docs.rs/imgpipe)

## Features

- 🖼️ **Image processing** — Resize, crop, pad, trim, rotate, flip, adjust and sharpen images.
- 🔤 **Text overlays** — Shape and fit text with the same line breaks at preview and export sizes.
- 📐 **Validation** — Check parameters, predicted sizes and peak pixel memory before running a pipeline.
- 📦 **Multiple outputs** — Share processing steps across variants, then choose a size and format for each.
- 🌐 **Browser editor** — Preview changes locally in a WebAssembly worker without uploading images.

## Crates

| Crate | Description | Version | Documentation |
|---|---|---|---|
| [`imgpipe`](crates/imgpipe/) | Decode, transform and encode images in Rust | [![crates.io](https://img.shields.io/crates/v/imgpipe?style=flat-square)](https://crates.io/crates/imgpipe) | [![docs.rs](https://img.shields.io/docsrs/imgpipe?style=flat-square)](https://docs.rs/imgpipe) |
| [`imgpipe-cli`](crates/imgpipe-cli/) | Run, validate and explain pipeline files | [![crates.io](https://img.shields.io/crates/v/imgpipe-cli?style=flat-square)](https://crates.io/crates/imgpipe-cli) | [CLI guide](crates/imgpipe-cli/README.md) |

## Quick start

With Rust 1.89 or later and a C compiler, install the CLI:

```bash
cargo install imgpipe-cli
```

Save this as `pipeline.json` next to `in.jpg`:

```json
{"version":1,"steps":[{"op":"resize","max_long_side":1280},{"op":"sharpen","amount":0.3}]}
```

```bash
imgpipe run -c pipeline.json in.jpg -o out.webp
```

This writes a sharpened, lossless WebP with a long side of at most 1280 pixels.
To run a pipeline from Rust, see the [library quick start](crates/imgpipe/README.md#quick-start).

## Examples

Try the [browser editor](https://imgpipe.skm.tools) or [run it locally](web/README.md).
For the encoder comparisons, run these commands from the repository root with
your own images. The JPEG comparison needs a pipeline with a JPEG output.

| Example | Description | Run |
|---|---|---|
| [PNG](crates/imgpipe/examples/png_compare.rs) | Compare output sizes and encoding times | `cargo run --release -p imgpipe --features png-optimize --example png_compare -- in.png` |
| [JPEG](crates/imgpipe/examples/jpeg_compare.rs) | Compare JPEG quality, size and speed | `cargo run --release -p imgpipe --features jpeg-mozjpeg --example jpeg_compare -- pipeline.toml in.jpg` |

## Documentation

| I want to… | Start here |
|---|---|
| Add custom steps | [Custom steps and JSON](crates/imgpipe/README.md#custom-steps-and-json) |
| Generate multiple sizes | [Several outputs](crates/imgpipe/README.md#several-outputs) |
| Draw captions | [Text](crates/imgpipe/README.md#text) |
| Run a batch | [Command-line examples](crates/imgpipe-cli/README.md#examples) |

## Feature flags

The `imgpipe` defaults are pure Rust. Programs shipping the default `jpeg`
feature must include the Independent JPEG Group acknowledgement below.

| Feature | Default | Description |
|---|:---:|---|
| `png` | ✅ | Decode and encode PNG |
| `jpeg` | ✅ | Decode and encode JPEG |
| `webp` | ✅ | Decode WebP and encode lossless WebP |
| `gif` | | Decode GIF, including animations |
| `overlay` | | Lay out and draw text |
| `schemars` | | Generate JSON Schema for pipeline files |
| `png-optimize` | | Optimize PNG with oxipng and libdeflate; enables `png` |
| `jpeg-mozjpeg` | | Optimize JPEG with MozJPEG on native targets; enables `jpeg` |
| `webp-libwebp` | | Encode lossy and lossless WebP with libwebp; enables `webp` |
| `wasm-libc-shim` | | Supply libc functions for C codecs in a final WebAssembly binary |

See the [library feature flags](crates/imgpipe/README.md#feature-flags) for C compiler and licence requirements.

## Platform support

| Platform | Support | Notes |
|---|---|---|
| Native Rust | Supported | Library and CLI |
| `wasm32-unknown-unknown` | Supported | Run synchronous pipelines in a worker. See [WebAssembly](crates/imgpipe/README.md#webassembly) for SIMD and C codec requirements. |

## Acknowledgements

This software is based in part on the work of the Independent JPEG Group.
See the [editor credits](web/README.md#acknowledgements) for the components, sample photo and fonts.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
