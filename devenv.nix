{
  config,
  inputs,
  lib,
  pkgs,
  ...
}:

let
  cwd = "${config.git.root}/web";
  port = toString config.processes."web:serve".ports.http.value;

  inherit (inputs.imgpipe.packages.${pkgs.stdenv.hostPlatform.system}) imgpipe;
  # Releases use the project toolchain even when the MSRV shell is active.
  toolchain =
    (inputs.rust-overlay.lib.mkRustBin { } pkgs).fromRustupToolchainFile
      ./rust-toolchain.toml;
  portableRustPlatform = inputs.portable-rust.lib.makePortableRustPlatform {
    inherit pkgs;
    rustToolchain = toolchain.override { extensions = [ ]; };
  };
  releaseTargets = with inputs.portable-rust.lib.targets; [
    aarch64-darwin
    aarch64-linux-glibc
    x86_64-linux-glibc
    x86_64-linux-musl
  ];
in
{
  cachix.pull = [ "sagikazarmark-ci" ];

  env = {
    # The C codecs (`webp-libwebp`, `png-optimize`) for wasm32-unknown-unknown:
    # an unwrapped clang (the wrapped one only targets the host), llvm-ar, and
    # libc headers from wasi-libc. The few libc functions they call come from
    # imgpipe's `wasm-libc-shim` feature; threads are compiled out.
    CC_wasm32_unknown_unknown = "${pkgs.llvmPackages.clang-unwrapped}/bin/clang";
    AR_wasm32_unknown_unknown = "${pkgs.llvmPackages.bintools-unwrapped}/bin/llvm-ar";
    CFLAGS_wasm32_unknown_unknown = "-isystem ${pkgs.pkgsCross.wasi32.wasilibc.dev}/include/wasm32-wasip1 -O2 -UWEBP_USE_THREAD -U_THREAD_SAFE";

    PLAYWRIGHT_BASE_URL = "http://127.0.0.1:${port}";
    WEBKIT_EGL_VENDOR = if pkgs.stdenv.isLinux then
      "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json" else "";
  };

  packages = with pkgs; [
    just
    actionlint
    caddy

    cargo-audit
    cargo-deny
    cargo-hack
    cargo-semver-checks
    cargo-release
    cargo-fuzz

    # MozJPEG's x86 SIMD (`jpeg-mozjpeg`). Without it mozjpeg-sys still
    # builds, in plain C.
    nasm
  ];

  browsers = {
    lightpanda = {
      enable = true;
      serve.enable = true;
      serve.protocols = [ "cdp" ];
    };

    playwright = {
      enable = true;
      packageLock = ./web/package-lock.json;
      browsers = [
        "chromium"
        "chromium-headless-shell"
        "firefox"
        "webkit"
        "ffmpeg"
      ];
    };
  };

  languages.rust = {
    enable = true;
    toolchainFile = lib.mkDefault ./rust-toolchain.toml;
  };

  languages.javascript = {
    enable = true;
    npm.enable = true;
  };

  dioxus = {
    enable = true;
    cargoLock = ./web/Cargo.lock;
  };

  tasks."web:assets" = {
    inherit cwd;
    description = "Install web dependencies and build the stylesheet and worker";
    exec = "just build-assets";
  };

  processes."web:assets" = {
    inherit cwd;
    after = [ "web:assets" ];
    exec = "just watch-assets";
  };

  processes."web:serve" = {
    inherit cwd;
    after = [ "devenv:processes:web:assets@started" ];
    ports.http.allocate = 8080;
    exec = "just serve --port ${port}";
    # dx returns HTTP 200 with a placeholder while compiling the client.
    ready = {
      exec = "${pkgs.curl}/bin/curl -fsS -H 'Accept: text/html' http://127.0.0.1:${port}/ | grep -Fq 'imgpipe-web.js'";
      period = 1;
    };
  };

  profiles.msrv.module.languages.rust = {
    toolchainFile = null;
    channel = "stable";
    version = lib.versions.pad 3 (lib.importTOML ./Cargo.toml).workspace.package.rust-version;
  };

  outputs.release = inputs.extras.lib.mkReleaseArtifacts pkgs {
    inherit (imgpipe) version;
    name = imgpipe.pname;
    binaries = lib.genAttrs' releaseTargets (target: {
      name = target.rustTarget;
      value = imgpipe.override {
        rustPlatform = portableRustPlatform;
        inherit target;
      };
    });
    archive.extraFiles = {
      LICENSE-APACHE = ./LICENSE-APACHE;
      LICENSE-MIT = ./LICENSE-MIT;
      "README.md" = ./README.md;
    };
  };
}
