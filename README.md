# imgpipe

[![ci](https://img.shields.io/github/actions/workflow/status/sagikazarmark/imgpipe/ci.yaml?style=flat-square&label=ci)](https://github.com/sagikazarmark/imgpipe/actions/workflows/ci.yaml)
[![openssf scorecard](https://api.securityscorecards.dev/projects/github.com/sagikazarmark/imgpipe/badge?style=flat-square&label=openssf%20scorecard)](https://securityscorecards.dev/viewer/?uri=github.com/sagikazarmark/imgpipe)

A linear image pipeline for native targets and `wasm32-unknown-unknown`:
decode untrusted bytes, run an ordered list of serializable steps (resize,
crop, pad, trim, rotate, flip, adjust, sharpen, text), encode one or more
outputs.

## Crates

| Crate | Description | |
| ----- | ----------- | - |
| [`imgpipe`](crates/imgpipe) | The library: decoding, steps, text overlay, encoders, and the WebAssembly notes | [![crates.io](https://img.shields.io/crates/v/imgpipe?style=flat-square)](https://crates.io/crates/imgpipe) [![docs.rs](https://img.shields.io/docsrs/imgpipe?style=flat-square)](https://docs.rs/imgpipe) |
| [`imgpipe-cli`](crates/imgpipe-cli) | The `imgpipe` command-line tool: run, validate and explain pipeline files | [![crates.io](https://img.shields.io/crates/v/imgpipe-cli?style=flat-square)](https://crates.io/crates/imgpipe-cli) |
| [`imgpipe-web`](web) | Dioxus editor for building, previewing and exporting pipelines locally in the browser | |

## Browser editor

Run `devenv up` and open the URL printed by `dx` (normally `http://127.0.0.1:8080`).
Start with the sample, or use **Clear** and **Add step**. Drag the handles or focus one
and use the arrow keys to reorder steps. **Import JSON** reads version 1 pipeline files;
**Export JSON** saves enabled steps. For example:

```json
{"version":1,"steps":[{"op":"resize","max_long_side":1280},{"op":"sharpen","amount":0.3}]}
```

Upload or drop a PNG, JPEG or WebP (up to 32 MiB and 32 megapixels). **Render preview**
runs the shared steps in a browser worker. Compare the result with **Original** and
download the rendered bytes as PNG, JPEG (quality 90) or lossless WebP. Changing format
renders again. Text steps can use the `anton` and `oswald` fonts. CLI `outputs` variants
are preserved in exported JSON; run them with the CLI.

The app has its own Cargo workspace in `web/`. Inside `devenv shell`:

```shell
just web-build                         # release bundle in web/dist/public
wrangler --cwd web dev                 # test the bundle locally
wrangler --cwd web deploy --dry-run    # check the deployment
just web-deploy                        # build and deploy after wrangler login
```

Cloudflare Workers Static Assets serves the bundle, including the WebAssembly engine.
Images never leave the browser. `devenv-extras` supplies Dioxus, worker-build and Wrangler;
the static deployment needs no server-side worker script. `devenv up` builds the engine
at startup and watches the Dioxus UI and Tailwind CSS. Restart after engine changes.

The [daisyUI components](https://github.com/sagikazarmark/dioxus-daisyui-components/tree/706c7a0916b7a6450cd90c059a7395a47672ddbc)
in `web/src/components` were installed with `dx components add button loading`.
The [sample photo](https://images.unsplash.com/photo-1501785888041-af3ef285b470) is from
[Unsplash](https://unsplash.com/license). Inter, Anton and Oswald are distributed under
the SIL Open Font License. This software is based in part on the work of the Independent JPEG Group.

## Development

The development environment is managed by [devenv](https://devenv.sh): it provides the Rust toolchain with the
wasm target, the wasm C toolchain for the C codecs, `wasm-bindgen-test-runner` and Node for the wasm tests,
the cargo tools CI uses and [just](https://just.systems).

Each CI job is a [just](justfile) recipe. List them with `just`, and run them all with:

```shell
just ci
```

The MSRV job runs `just msrv` in the `msrv` devenv profile, which replaces the stable toolchain with the
`rust-version` in `Cargo.toml`:

```shell
devenv --profile msrv shell -- just msrv
```

See the individual crate READMEs for crate-specific tests (e.g. the golden images of `imgpipe`).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.
