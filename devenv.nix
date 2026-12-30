{
  inputs,
  lib,
  pkgs,
  ...
}:

let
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
  imports = [
    inputs.dioxus.devenvModules.default
    (inputs.extras + "/modules/integrations/browsers.nix")
    ./web/_devenv.nix
  ];

  cachix.pull = [ "sagikazarmark-ci" ];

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

  languages.rust = {
    enable = true;
    toolchainFile = lib.mkDefault ./rust-toolchain.toml;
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
