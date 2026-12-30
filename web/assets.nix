{
  lib,
  runCommand,
  importNpmLock,
  nodejs,
  just,
}:

let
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
runCommand "imgpipe-web-assets" { } ''
  cp -R ${src}/. .
  ln -s ${modules}/node_modules node_modules
  ${lib.getExe just} css

  # Keep the path used by asset! without copying the entire node_modules tree.
  font=node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2
  install -Dm644 "$font" "$out/$font"
  mv public "$out/"
''
