{
  lib,
  projectArgs,
  importNpmLock,
  nodejs,
  just,
  lld,
  buildDioxusBundle,
}:

buildDioxusBundle (projectArgs {
  root = ./.;
  src = import ../nix/source.nix {
    inherit lib;
    files = [
      ../.cargo/config.toml
      ../crates/imgpipe/tests/fonts
      ./Cargo.toml
      ./Cargo.lock
      ./Dioxus.toml
      ./engine
      ./protocol
      ./assets
      ./public
      ./src
      ./style.css
      ./justfile
      ./package.json
    ];
  };
  cargoRoot = "web";
  cargoLock.outputHashes."dioxus-primitives-0.0.1" = "sha256-xkrKRdeqOqJjMxruNeaKXcJempSx/JkkooxPgvyq5PU=";
  fullstack = false;
  # The worker is linked by Cargo before dx runs.
  nativeBuildInputs = [ lld ];
  preBuild =
    let
      modules = importNpmLock.buildNodeModules {
        inherit nodejs;

        npmRoot = ./.;
        derivationArgs.npmFlags = [ "--ignore-scripts" ];
      };
    in
    ''
      (
        cd web
        # Dioxus requires the Inter font's resolved path to be inside the crate.
        cp -R ${modules}/node_modules node_modules
        ${lib.getExe just} engine css
      )
    '';
})
