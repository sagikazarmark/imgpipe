{
  pkgs,
  lib,
  config,
  ...
}:

{
  dioxus = {
    enable = true;

    cargoLock = ./web/Cargo.lock;

    serve = {
      enable = true;
      directory = "web";
      extraArgs = [
        "--platform"
        "web"
      ];
    };
  };
  wrangler.enable = true;

  tasks."web:prepare" = {
    exec = "just web-prepare";
    before = [
      "devenv:processes:dioxus"
      "devenv:processes:css"
    ];
  };
  processes.css = {
    exec = "npm run watch";
    cwd = "${config.devenv.root}/web";
  };

  env = {
    # The C codecs (`webp-libwebp`, `png-optimize`) for wasm32-unknown-unknown:
    # an unwrapped clang (the wrapped one only targets the host), llvm-ar, and
    # libc headers from wasi-libc. The few libc functions they call come from
    # imgpipe's `wasm-libc-shim` feature; threads are compiled out.
    CC_wasm32_unknown_unknown = "${pkgs.llvmPackages.clang-unwrapped}/bin/clang";
    AR_wasm32_unknown_unknown = "${pkgs.llvmPackages.bintools-unwrapped}/bin/llvm-ar";
    CFLAGS_wasm32_unknown_unknown = "-isystem ${pkgs.pkgsCross.wasi32.wasilibc.dev}/include/wasm32-wasip1 -O2 -UWEBP_USE_THREAD -U_THREAD_SAFE";
  };

  packages = with pkgs; [
    just

    cargo-deny
    cargo-hack
    cargo-semver-checks
    cargo-release
    cargo-fuzz

    # Web assets and the wasm32 tests (wasm-bindgen-test-runner).
    nodejs

    # MozJPEG's x86 SIMD (`jpeg-mozjpeg`). Without it mozjpeg-sys still
    # builds, in plain C.
    nasm
  ];

  languages.rust = {
    enable = true;
    channel = "stable";
    # Rust 1.95–1.98 miscompile wasm SIMD U8x4 alpha division (rust#157456).
    version = lib.mkDefault "1.100.0";
    wasm = {
      enable = true;
      wasm-bindgen-test-runner.enable = true;
    };
  };

  profiles = {
    # The minimum supported Rust version (`rust-version` in Cargo.toml) in
    # place of the latest stable.
    msrv.module = {
      languages.rust.version = lib.versions.pad 3 (fromTOML (builtins.readFile ./Cargo.toml))
      .workspace.package.rust-version;
    };
  };
}
