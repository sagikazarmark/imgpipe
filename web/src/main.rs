#[allow(dead_code)]
mod components;
mod editor;
mod model;
mod settings;

use components::button::Button;
use dioxus::prelude::*;
use lucide_dioxus as icon;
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
                                            studio.editor.set(editor);
                                            studio.preview.write().original = true;
                                            studio.error.set(None);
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
    let mut dragging = use_signal(|| false);
    let preview = studio.preview.read();
    let busy = preview.busy;
    let output = preview
        .rendered
        .as_ref()
        .and_then(|(pipeline, photo)| studio.editor.read().matches(pipeline).then_some(photo));
    let original = preview.original || output.is_none();
    let shown = if original {
        &preview.source
    } else {
        output.unwrap()
    };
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
                class: if dragging() { "dropping" },
                ondragover: move |event| {
                    event.prevent_default();
                    dragging.set(true);
                },
                ondragleave: move |_| dragging.set(false),
                ondrop: move |event| {
                    event.prevent_default();
                    dragging.set(false);
                    zoom.set(100);
                    studio.upload(event.data_transfer().files());
                },
                div { class: "viewport",
                    div {
                        class: "frame",
                        style: "width:{zoom}%; height:{zoom}%;",
                        img {
                            class: "picture",
                            draggable: false,
                            alt: if original { "Original image" } else { "Rendered preview" },
                            src: "{shown.url}",
                            style: "--ratio:{shown.width}/{shown.height};",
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
                        title: "Reset zoom",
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
                if dragging() {
                    div { class: "drop-message", "Drop your image here" }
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
                        disabled: busy,
                        onclick: move |_| {
                            if studio
                                .preview
                                .peek()
                                .rendered
                                .as_ref()
                                .is_some_and(|(pipeline, _)| studio.editor.peek().matches(pipeline))
                            {
                                studio.preview.write().original = false;
                            } else {
                                studio.render();
                            }
                        },
                        "Preview"
                    }
                }
                div { class: "actions flex items-center gap-2.5",
                    if let Some(photo) = output {
                        span { class: "output-details", "{photo.details()}" }
                    }
                    select {
                        class: "select",
                        aria_label: "Download format",
                        value: "{preview.format}",
                        disabled: busy,
                        onchange: move |event| {
                            studio.preview.write().format = event.value();
                            studio.preview.write().rendered = None;
                            studio.render();
                        },
                        option { value: "png", "PNG" }
                        option { value: "jpeg", "JPEG" }
                        option { value: "webp", "WebP" }
                    }
                    if let Some(photo) = output.filter(|_| !busy) {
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
