{
  lib,
  rustPlatform,
  stdenv,
  target ? null,
  version,
}:

rustPlatform.buildRustPackage (
  {
    inherit version;
    pname = "imgpipe-cli";
    src = import ../../nix/source.nix {
      inherit lib;
      files = [ ./src ];
    };
    cargoLock.lockFile = ../../Cargo.lock;
    buildAndTestSubdir = "crates/imgpipe-cli";
    env.CARGO_PROFILE_RELEASE_LTO = "thin";
    meta.mainProgram = "imgpipe";
  }
  // lib.optionalAttrs (target != null) {
    inherit target;
    bin = "imgpipe";
    # Cargo fingerprints the vendor path, which varies per build on Darwin.
    cacheDependencies = stdenv.buildPlatform.isLinux;
  }
)
