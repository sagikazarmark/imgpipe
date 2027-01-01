{
  config,
  pkgs,
  ...
}:

let
  cwd = "${config.git.root}/web";
  port = toString config.processes."web:serve".ports.http.value;
in
{
  env = {
    PLAYWRIGHT_BASE_URL = "http://127.0.0.1:${port}";
    WEBKIT_EGL_VENDOR = if pkgs.stdenv.isLinux then
      "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json" else "";
  };

  packages = [ pkgs.caddy ];

  browsers = {
    lightpanda = {
      enable = true;
      serve.enable = true;
      serve.protocols = [ "cdp" ];
    };

    playwright = {
      enable = true;
      packageLock = ./package-lock.json;
      browsers = [
        "chromium"
        "chromium-headless-shell"
        "firefox"
        "webkit"
        "ffmpeg"
      ];
    };
  };

  languages.javascript = {
    enable = true;
    npm.enable = true;
  };

  dioxus = {
    enable = true;
    cargoLock = ./Cargo.lock;
  };

  tasks."web:assets" = {
    inherit cwd;
    description = "Install web dependencies and build the stylesheet and worker";
    exec = "just build-assets";
  };

  processes."web:assets" = {
    inherit cwd;
    after = [ "web:assets" ];
    exec = "just watch-assets";
  };

  processes."web:serve" = {
    inherit cwd;
    after = [ "devenv:processes:web:assets@started" ];
    ports.http.allocate = 8080;
    exec = "just serve --port ${port}";
    # dx returns HTTP 200 with a placeholder while compiling the client.
    ready = {
      exec = "${pkgs.curl}/bin/curl -fsS -H 'Accept: text/html' http://127.0.0.1:${port}/ | grep -Fq 'imgpipe-web.js'";
      period = 1;
    };
  };
}
