# imgpipe-cli

[![crates.io](https://img.shields.io/crates/v/imgpipe-cli?style=flat-square)](https://crates.io/crates/imgpipe-cli)
[![Rust version](https://img.shields.io/crates/msrv/imgpipe-cli?style=flat-square)](https://crates.io/crates/imgpipe-cli)

**Run, validate and explain image pipeline files from the command line.**

Part of [imgpipe](https://github.com/sagikazarmark/imgpipe).

## Quick start

Requires Rust **1.89 or later** and a C compiler.

```bash
cargo install imgpipe-cli
```

Save this pipeline as `pipeline.toml`:

```toml
version = 1

[[steps]]
op = "resize"
max_long_side = 1600

[[steps]]
op = "sharpen"
amount = 0.3

[[outputs]]
name = "{stem}/full.{hash8}.webp"   # {stem} {ext} {w} {h} {hash8}
format = "webp"
lossless = true

[[outputs]]
name = "{stem}/thumb-{w}x{h}.png"
format = "png"
tail = [{ op = "resize", max_long_side = 320 }]
```

Run it on a JPEG in the same directory:

```bash
imgpipe run -c pipeline.toml in.jpg --out-dir dist/
```

This writes a lossless WebP and a PNG thumbnail under `dist/in/`.

## Examples

```bash
imgpipe run -c pipeline.toml in.jpg -o out.webp            # one output, format from the extension
imgpipe run -c pipeline.toml 'raw/*.jpg' --out-dir dist/   # every [[outputs]] entry
imgpipe run -c pipeline.toml in.jpg -o out.png --font anton=Anton-Regular.ttf --var caption=hi
imgpipe validate -c pipeline.toml --input 4000x3000        # parameters, encoders, memory
imgpipe explain -c pipeline.toml                           # resolved steps and sizes
imgpipe schema > pipeline.schema.json                      # JSON Schema for editor completion
imgpipe --help
```

Pipeline files can also be JSON (`.json`). `run` processes inputs in parallel
(`--jobs`), prints one line per output (or JSON with `--format json`) and
exits non-zero if any input failed. With `-o`,
the first `[[outputs]]` entry of the output's format, if any, supplies its
extra steps and encoder settings.

See the [imgpipe README](https://crates.io/crates/imgpipe) for the steps,
their parameters and defaults.

## Compatibility

The binary is built with imgpipe's `png`, `jpeg`, `webp`, `gif`, `overlay`,
`schemars` and `png-optimize` features. `png-optimize` compiles libdeflate
(C), so installing needs a C compiler. This software is based in part on
the work of the Independent JPEG Group.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
