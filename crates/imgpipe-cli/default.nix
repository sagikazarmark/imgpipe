{
  lib,
  buildRustPackage,
  target,
  version,
}:

buildRustPackage {
  inherit version target;

  pname = "imgpipe-cli";
  bin = "imgpipe";
  src = import ../../nix/source.nix {
    inherit lib;
    files = [ ./src ];
  };
  cargoLock.lockFile = ../../Cargo.lock;
  env.CARGO_PROFILE_RELEASE_LTO = "thin";
  meta.mainProgram = "imgpipe";
}
