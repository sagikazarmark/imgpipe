{
  lib,
  projectArgs,
  fetchFonts,
  callPackage,
  just,
  lld,
  buildDioxusBundle,
}:

let
  assets = callPackage ./assets.nix { inherit fetchFonts; };
in
buildDioxusBundle (projectArgs {
  root = ./.;
  src = import ../nix/source.nix {
    inherit lib;
    files = [
      ../.cargo/config.toml
      ./Cargo.toml
      ./Cargo.lock
      ./Dioxus.toml
      ./engine
      ./protocol
      ./assets
      ./public
      ./src
      ./justfile
    ];
  };
  cargoRoot = "web";
  cargoLock.outputHashes."dioxus-primitives-0.0.1" =
    "sha256-xkrKRdeqOqJjMxruNeaKXcJempSx/JkkooxPgvyq5PU=";
  fullstack = false;
  # The worker is linked by Cargo before dx runs.
  nativeBuildInputs = [ lld ];
  preBuild = ''
    # asset! rejects symlinks that resolve outside the crate.
    cp -R ${assets}/. web/
    (cd web && ${lib.getExe just} build-engine)
  '';
})
