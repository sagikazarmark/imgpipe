{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    portable-rust = {
      url = "github:sagikazarmark/portable-rust.nix/v0.3.0";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.rust-overlay.follows = "rust-overlay";
    };
    dioxus = {
      url = "github:sagikazarmark/dioxus.nix/v0.1.0";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.rust-overlay.follows = "rust-overlay";
      inputs.portable-rust.follows = "portable-rust";
    };
    fontsource = {
      url = "github:sagikazarmark/fontsource-rs/v0.1.0";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  nixConfig = {
    extra-substituters = [ "https://sagikazarmark.cachix.org" ];
    extra-trusted-public-keys = [
      "sagikazarmark.cachix.org-1:1glSvkErhHaIMS4TwsiBJEmRT7Agk4IECVhzdvn8Ltg="
    ];
  };

  outputs =
    {
      nixpkgs,
      rust-overlay,
      dioxus,
      fontsource,
      ...
    }:
    let
      inherit (nixpkgs) lib;
      inherit ((lib.importTOML ./Cargo.toml).workspace.package) version;

      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];

      forEachSystem = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      mkImgpipe = pkgs: pkgs.callPackage ./crates/imgpipe-cli { inherit version; };
    in
    {
      overlays.default = final: _prev: {
        imgpipe = mkImgpipe final;
      };

      packages = forEachSystem (
        pkgs:
        let
          toolchain = (rust-overlay.lib.mkRustBin { } pkgs).fromRustupToolchainFile ./rust-toolchain.toml;
          dioxusPlatform = dioxus.lib.platformFromCargoLock {
            inherit pkgs;
            rustToolchain = toolchain.override { extensions = [ ]; };
            lockFile = ./web/Cargo.lock;
          };
        in
        rec {
          default = imgpipe;
          imgpipe = mkImgpipe pkgs;

          web = pkgs.callPackage ./web {
            inherit (dioxus.lib) projectArgs;
            inherit (dioxusPlatform) buildDioxusBundle;
            inherit (fontsource.lib) fetchFonts;
          };
        }
      );
    };
}
