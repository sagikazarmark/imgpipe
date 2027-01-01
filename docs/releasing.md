# Building and releasing imgpipe

## Reproducible builds

Run these commands from the repository root with Nix flakes enabled. Each
`nix build` updates the `result` symlink.

```bash
# CLI for the current system (also the default output).
nix build .#imgpipe
./result/bin/imgpipe --version

# Static web app, including CSS and the WebAssembly worker. Serve result/public/.
nix build .#web

# Stage the web build for local testing.
devenv shell -- just web build

# Build all CLI release archives. devenv prints the output directory.
devenv build outputs.release

# Build a single CLI release archive.
devenv build outputs.release.targets.x86_64-unknown-linux-musl
```

`flake.lock` pins the CLI and web build inputs. The development shell uses
the flake's Rust toolchain and imports `extras/modules` for Dioxus and browsers.
Both the shell and the flake build select `dx` and `wasm-bindgen` from `web/Cargo.lock`. The `web`
build uses a separate [asset derivation](../web/assets.nix) with Tailwind CSS,
daisyUI and Inter pinned by `web/package-lock.json`. Tailwind scans `web/src/`
for RSX classes. The build copies the generated stylesheet and Inter font into
the crate, then builds the WebAssembly worker before bundling the app.

For local development, `devenv up web:serve` installs the locked npm
dependencies, builds the stylesheet and worker, and starts the CSS watcher and Dioxus
server. To build the assets, run `devenv shell -- just web build-assets`.

## Checks

Run `devenv shell -- just ci` for the workspace checks. Run the minimum
supported Rust version check with `devenv --profile msrv shell -- just msrv`.
The library warns on missing docs and missing `Debug` implementations.
Unsafe code is denied except for the C interfaces and the counting allocator.
The initial all-features library check found 280 Clippy pedantic warnings.
Review numeric conversions and error documentation before enabling `pedantic`.

### Tests

The library's `tests/overlay.rs` needs `overlay` and `png`. Run it from
the repository root with `just test` or select a feature set:

```bash
cargo test -p imgpipe --all-features       # the C codecs need a C compiler
cargo test -p imgpipe --features overlay   # pure Rust, including the text tests
```

### Golden images

Golden images live in `crates/imgpipe/tests/golden`. Comparisons allow small SIMD rounding
differences, so the same goldens pass in wasm. After an intended change,
regenerate them natively and review the diff:

```bash
just update-goldens
```

### WebAssembly tests

The integration tests also run in wasm under Node, with
`wasm-bindgen-test-runner` as the runner and `+simd128` (see
`.cargo/config.toml`):

```bash
just test-wasm
```

Testing the C codecs in wasm (`--features webp-libwebp,png-optimize,wasm-libc-shim --test codecs`)
needs the wasm C toolchain described under [WebAssembly](../crates/imgpipe/README.md#webassembly); the devenv shell provides it.

### Fuzzing

The daily fuzz job checks decoding and the JSON/TOML pipeline paths with
small pixel and step limits. To run locally with nightly and `cargo-fuzz`:

```bash
cargo run --locked --manifest-path fuzz/Cargo.toml --example seeds
cargo +nightly fuzz run decode -- -dict=fuzz/decode.dict -max_total_time=300 -max_len=262144
cargo +nightly fuzz run pipeline -- -dict=fuzz/pipeline.dict -max_total_time=300 -max_len=16384
```

## Previews and releases

`devenv.nix` packages the flake's CLI for each release target using `portable-rust.nix`.
CI builds the web app and CLI targets in parallel, uploading a `web` artifact
and one `cli-<target>` artifact per target. When the artifacts are ready,
`deploy` and `e2e` run independently. Pushes to `main` update the `main`
Cloudflare preview. Non-bot pull requests from this repository
get a `pr-<number>` preview and a comment with the link.

The [manual release workflow](../.github/workflows/release.yaml) publishes
`imgpipe` and `imgpipe-cli` to crates.io and attaches the four CLI archives to the
GitHub Release. Only stable releases deploy the web app to `imgpipe.skm.tools`.

The version commit also updates the local `imgpipe` entry in `web/Cargo.lock`
and `fuzz/Cargo.lock`. The workflow verifies both public crates before pushing
the version commit. The CLI and web builds must succeed before the workflow
creates the annotated tag and publishes crates. The browser matrix runs in CI.

If publication fails after tagging, fix the failure and use **Re-run failed jobs**
in the original run. Already published crates are skipped. Check for an existing
GitHub Release or draft after an interrupted upload. If only deployment failed,
retry it while the `web` artifact is available (30 days).
