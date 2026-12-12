#[allow(dead_code)]
mod components;
mod editor;
mod model;
mod position;
mod settings;

use components::button::Button;
use dioxus::prelude::*;
use dioxus_icons::lucide as icon;
use model::{Editor, Preview, Studio};

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut studio = Studio {
        editor: use_signal(Editor::sample),
        preview: use_signal(Preview::default),
        error: use_signal(|| None),
    };
    let mut dark = use_signal(|| false);
    use_effect(move || studio.render());

    rsx! {
        div { class: "studio", "data-theme": if dark() { "dark" } else { "light" },
            header {
                div { class: "shell flex items-center justify-between",
                    h1 { class: "flex items-center gap-2.5",
                        img { src: "/logo.svg", alt: "" }
                        "imgpipe"
                    }
                    nav { class: "flex items-center gap-2.5",
                        label { class: "btn file-button",
                            icon::FileUp { size: 17 }
                            span { "Import" }
                            span { class: "hidden sm:inline", " JSON" }
                            input {
                                r#type: "file",
                                accept: ".json,application/json",
                                aria_label: "Import JSON",
                                onclick: move |_| {
                                    document::eval("document.querySelector('input[accept*=json]').value = ''");
                                },
                                onchange: move |event| async move {
                                    let Some(file) = event.files().into_iter().next() else { return };
                                    let result = if file.size() > 1 << 20 {
                                        Err("Pipeline files must be under 1 MB.".to_string())
                                    } else {
                                        file.read_string()
                                            .await
                                            .map_err(|e| e.to_string())
                                            .and_then(|s| Editor::import(&s))
                                    };
                                    match result {
                                        Ok(editor) => {
                                            studio.edit(|current| *current = editor);
                                        }
                                        Err(e) => studio.error.set(Some(e)),
                                    }
                                },
                            }
                        }
                        Button {
                            onclick: move |_| studio.editor.read().export(),
                            title: "Save enabled steps as a JSON pipeline",
                            icon::FileDown { size: 17 }
                            span { "Export" }
                            span { class: "hidden sm:inline", " JSON" }
                        }
                        i { class: "separator" }
                        button {
                            class: "tool",
                            title: "Switch color theme",
                            onclick: move |_| dark.toggle(),
                            if dark() {
                                icon::Sun { size: 20 }
                            } else {
                                icon::MoonStar { size: 20 }
                            }
                        }
                    }
                }
            }
            main { class: "shell",
                editor::Sidebar { studio }
                Canvas { studio }
            }
            footer { class: "shell flex items-center justify-between",
                span { class: "flex items-center gap-2",
                    icon::ShieldCheck { size: 16 }
                    "Images are processed locally in your browser."
                }
                a {
                    href: "https://github.com/sagikazarmark/imgpipe",
                    target: "_blank",
                    rel: "noopener",
                    class: "flex items-center gap-1.5",
                    "GitHub"
                    icon::ArrowUpRight { size: 15 }
                }
            }
            if let Some(message) = studio.error.read().as_ref() {
                div { class: "notice", role: "alert",
                    "{message}"
                    button {
                        class: "tool",
                        title: "Dismiss error",
                        onclick: move |_| studio.error.set(None),
                        icon::X { size: 17 }
                    }
                }
            }
        }
    }
}

#[component]
fn Canvas(mut studio: Studio) -> Element {
    let mut zoom = use_signal(|| 100);
    let mut expanded = use_signal(|| false);
    let preview = studio.preview.read();
    let busy = preview.busy;
    let current = preview.current(&studio.editor.read());
    let output = preview.displayed();
    let original = preview.original;
    let shown = output.filter(|_| !original).unwrap_or(&preview.source);
    let name = &preview.name;
    let details = preview.source.details();
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    let download = format!("{stem}-processed.{}", preview.format);

    rsx! {
        section {
            class: "panel preview",
            class: if expanded() { "expanded" },
            onkeydown: move |event| {
                if event.key() == Key::Escape {
                    expanded.set(false)
                }
            },
            div { class: "source flex items-center gap-3",
                img { class: "thumb", src: "{preview.source.url}", alt: "" }
                div { class: "min-w-0 flex-1",
                    h2 { class: "truncate", "{name}" }
                    p { "{details}" }
                }
                label {
                    class: "btn file-button",
                    title: "Choose or drop a PNG, JPEG or WebP (up to 32 MB)",
                    icon::Upload { size: 17 }
                    "Upload image"
                    input {
                        r#type: "file",
                        disabled: busy,
                        accept: "image/jpeg,image/png,image/webp",
                        aria_label: "Upload image",
                        onclick: move |_| {
                            document::eval("document.querySelector('input[accept*=jpeg]').value = ''");
                        },
                        onchange: move |event| {
                            zoom.set(100);
                            studio.upload(event.files());
                        },
                    }
                }
            }
            div {
                class: "stage",
                onmounted: move |_| {
                    document::eval(include_str!("viewport.js"));
                },
                ondrop: move |event| {
                    event.prevent_default();
                    let files = event.data_transfer().files();
                    if !busy && !files.is_empty() {
                        zoom.set(100);
                        studio.upload(files);
                    }
                },
                div { class: "viewport",
                    div {
                        class: "frame",
                        style: "--zoom:{zoom}; --ratio:{shown.width}/{shown.height};",
                        canvas {
                            id: "lossless-preview",
                            class: "picture",
                            hidden: !shown.painted,
                            role: "img",
                            aria_label: "Rendered preview",
                        }
                        if !shown.painted {
                            img {
                                class: "picture",
                                draggable: false,
                                alt: if original { "Original image" } else { "Rendered preview" },
                                src: "{shown.url}",
                            }
                        }
                    }
                }
                div { class: "zoom flex items-center",
                    button {
                        class: "tool",
                        title: "Zoom out",
                        disabled: zoom() <= 25,
                        onclick: move |_| zoom -= 25,
                        icon::Minus { size: 16 }
                    }
                    button {
                        class: "reset-zoom",
                        title: "Reset zoom to fit",
                        onclick: move |_| zoom.set(100),
                        "{zoom}%"
                    }
                    button {
                        class: "tool",
                        title: "Zoom in",
                        disabled: zoom() >= 400,
                        onclick: move |_| zoom += 25,
                        icon::Plus { size: 16 }
                    }
                    i { class: "separator" }
                    button {
                        class: "tool",
                        title: "Toggle fullscreen preview",
                        onclick: move |_| expanded.toggle(),
                        if expanded() {
                            icon::Minimize { size: 16 }
                        } else {
                            icon::Maximize { size: 16 }
                        }
                    }
                }
                div { class: "drop-message",
                    div {
                        icon::Upload { size: 28 }
                        if busy { "Wait for the preview to finish" }
                        else { "Drop your image here" }
                        small { "PNG, JPEG or WebP · Up to 32 MB" }
                    }
                }
            }
            div { class: "output flex items-center justify-between gap-3",
                div { class: "switcher flex",
                    button {
                        aria_pressed: original,
                        onclick: move |_| studio.preview.write().original = true,
                        "Original"
                    }
                    button {
                        aria_pressed: !original,
                        onclick: move |_| studio.preview.write().original = false,
                        "Preview"
                    }
                }
                div { class: "actions flex items-center gap-2.5",
                    if preview.pending() {
                        span { class: "output-details", if preview.interim.is_some() { "Encoding…" } else { "Updating…" } }
                    } else if !current {
                        span { class: "output-details", "Out of date" }
                    } else if let Some(photo) = output {
                        span { class: "output-details", "{photo.details()}" }
                    }
                    select {
                        class: "select",
                        aria_label: "Download format",
                        value: "{preview.format}",
                        disabled: busy,
                        onchange: move |event| {
                            studio.preview.write().format = event.value();
                            if current { studio.render(); } else { studio.changed(0); }
                        },
                        option { value: "png", "PNG" }
                        option { value: "jpeg", "JPEG" }
                        option { value: "webp", "WebP" }
                    }
                    if let Some(photo) = output.filter(|_| current && !preview.pending()) {
                        a {
                            class: "btn download",
                            href: "{photo.url}",
                            download,
                            icon::Download { size: 17 }
                            "Download"
                        }
                    } else {
                        button {
                            class: "btn download",
                            disabled: true,
                            title: "Render a preview to download",
                            icon::Download { size: 17 }
                            "Download"
                        }
                    }
                }
            }
        }
    }
}
