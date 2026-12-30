{
  lib,
  pkgs,
  runCommand,
  fetchFonts,
  python3Packages,
  importNpmLock,
  nodejs,
  just,
}:

let
  fonts = fetchFonts {
    inherit pkgs;
    manifest = ./fontsource.toml;
  };
  modules = importNpmLock.buildNodeModules {
    inherit nodejs;
    npmRoot = ./.;
    derivationArgs.npmFlags = [ "--ignore-scripts" ];
  };
  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./src # Tailwind scans the RSX classes.
      ./style.css
      ./justfile
      ./package.json
    ];
  };
in
runCommand "imgpipe-web-assets" { nativeBuildInputs = [ python3Packages.fonttools ]; } ''
  cp -R ${src}/. .
  ln -s ${modules}/node_modules node_modules
  ${lib.getExe just} css prepare-fonts ${fonts}
  mkdir -p "$out"
  mv public fonts "$out/"
''
