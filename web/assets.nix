{
  lib,
  fetchurl,
  runCommand,
  importNpmLock,
  nodejs,
  just,
}:

let
  googleFonts = "https://raw.githubusercontent.com/google/fonts/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl";
  anton = fetchurl {
    url = "${googleFonts}/anton/Anton-Regular.ttf";
    sha256 = "a4ba3a92350ebb031da0cb47630ac49eb265082ca1bc0450442f4a83ab947cab";
  };
  oswald = fetchurl {
    url = "${googleFonts}/oswald/Oswald%5Bwght%5D.ttf";
    sha256 = "5b38c246e255a12f5712d640d56bcced0472466fc68983d2d0410ec0457c2817";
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
runCommand "imgpipe-web-assets" { } ''
  cp -R ${src}/. .
  ln -s ${modules}/node_modules node_modules
  ${lib.getExe just} css

  # Keep the path used by asset! without copying the entire node_modules tree.
  font=node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2
  install -Dm644 "$font" "$out/$font"
  install -Dm644 ${anton} "$out/fonts/anton.ttf"
  install -Dm644 ${oswald} "$out/fonts/oswald.ttf"
  mv public "$out/"
''
