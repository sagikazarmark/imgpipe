{
  lib,
  files,
}:
lib.fileset.toSource {
  root = ../.;
  fileset = lib.fileset.unions (
    [
      ../Cargo.toml
      ../Cargo.lock
      ../crates/imgpipe/Cargo.toml
      ../crates/imgpipe/examples
      ../crates/imgpipe/src
      ../crates/imgpipe/tests/overlay.rs
      ../crates/imgpipe-cli/Cargo.toml
    ]
    ++ files
  );
}
