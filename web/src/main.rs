mod browser;
#[allow(dead_code)]
mod components;
mod editor;
mod model;
mod position;
mod settings;
mod viewport;
mod worker;

use components::button::Button;
use dioxus::prelude::*;
use dioxus_icons::lucide as icon;
use model::{Editor, ImageChange, Preview, Studio};

const INTER: Asset = asset!("/fonts/inter.woff2");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut studio = Studio {
        editor: use_signal(Editor::default),
        preview: use_signal(Preview::default),
        error: use_signal(|| None),
    };
    let mut dark = use_signal(|| false);
    let mut importing = use_signal(|| false);
    let mut positioning = use_signal(|| None::<usize>);
    let expanded = use_signal(|| false);
    browser::use_preview_keys(expanded);
    let mut incoming = use_signal(|| None::<(String, Editor)>);
    let invalid = use_memo(move || studio.editor.read().invalid());
    let focus = browser::use_focus();
    let mut cancel_import = move || {
        incoming.set(None);
        focus.call("#import-json".into());
    };

    rsx! {
        document::Title { "imgpipe — Image pipeline editor" }
        document::Link { rel: "icon", href: "/logo.svg" }
        document::Stylesheet { href: "/style.css" }
        document::Style {
            "@font-face {{
                font-family: Inter;
                font-weight: 100 900;
                src: url('{INTER}') format('woff2');
                font-display: swap;
            }}"
        }
        div { class: "studio min-h-dvh", "data-theme": if dark() { "dark" } else { "light" },
            header { class: "border-b border-base-300 bg-base-100",
                inert: expanded().then_some(""),
                div { class: "shell flex items-center justify-between",
                    h1 { class: "flex items-center gap-2.5",
                        img { class: "w-9", src: "/logo.svg", alt: "" }
                        "imgpipe"
                    }
                    nav { class: "flex items-center gap-2.5",
                        label { class: "btn file-button",
                            icon::FileUp { size: 17 }
                            span { "Import" }
                            span { class: "hidden sm:inline", " JSON" }
                            input {
                                id: "import-json",
                                r#type: "file",
                                disabled: importing(),
                                accept: ".json,application/json",
                                aria_label: "Import JSON",
                                onclick: browser::reset_file,
                                onchange: move |event| async move {
                                    let Some(file) = event.files().into_iter().next() else { return };
                                    if importing() || incoming.peek().is_some() { return; }
                                    importing.set(true);
                                    let result = if file.size() > 1 << 20 {
                                        Err("Choose a pipeline file up to 1 MB.".to_string())
                                    } else {
                                        file.read_string()
                                            .await
                                            .map_err(|_| "Could not read the pipeline. Choose a readable JSON file.".to_string())
                                            .and_then(|s| Editor::import(&s))
                                    };
                                    importing.set(false);
                                    match result {
                                        Ok(editor) if studio.editor.peek().has_draft() => {
                                            studio.error.set(None);
                                            incoming.set(Some((file.name(), editor)));
                                        }
                                        Ok(editor) => {
                                            studio.editor.write().replace(editor);
                                            studio.changed(0);
                                            focus.call("#import-json".into());
                                        }
                                        Err(e) => {
                                            studio.error.set(Some(e));
                                            focus.call("#import-json".into());
                                        }
                                    }
                                },
                            }
                        }
                        Button {
                            disabled: invalid(),
                            onclick: move |_| {
                                if let Err(e) = studio.editor.read().export() { studio.error.set(Some(e)); }
                            },
                            title: if invalid() { "Correct the dimensions before exporting" } else { "Save enabled steps as a JSON pipeline" },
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
            main { class: "shell grid gap-6",
                editor::Sidebar { studio, importing: importing(), positioning, inert: expanded() }
                Canvas { studio, expanded }
            }
            footer { class: "shell flex items-center justify-between",
                inert: expanded().then_some(""),
                span { class: "flex items-center gap-2",
                    icon::ShieldCheck { size: 16 }
                    "Images are processed locally in your browser."
                }
                a {
                    href: "https://github.com/sagikazarmark/imgpipe",
                    target: "_blank",
                    rel: "noopener",
                    class: "flex items-center gap-1.5 hover:text-accent",
                    "GitHub"
                    icon::ArrowUpRight { size: 15 }
                }
            }
            if let Some((name, editor)) = incoming.read().as_ref() {
                dialog {
                    class: "chooser",
                    aria_labelledby: "replace-title",
                    aria_describedby: "replace-detail",
                    onmounted: browser::show_modal,
                    oncancel: move |_| cancel_import(),
                    h2 { id: "replace-title", "Replace pipeline?" }
                    p { id: "replace-detail", class: "mt-2 mb-5 text-secondary wrap-anywhere",
                        bdi { class: "font-semibold", "{name}" }
                        " contains {editor.rows.len()} "
                        if editor.rows.len() == 1 { "step" } else { "steps" }
                        if studio.editor.read().has_outputs() {
                            ". Importing it will replace your current steps and output variants."
                        } else {
                            ". Importing it will replace your current steps."
                        }
                    }
                    div { class: "flex flex-wrap justify-end gap-2",
                        button { class: "btn", onclick: move |_| cancel_import(), "Cancel" }
                        button {
                            class: "btn btn-error",
                            onclick: move |_| {
                                if let Some((_, editor)) = incoming.write().take() {
                                    positioning.set(None);
                                    studio.editor.write().replace(editor);
                                    studio.changed(0);
                                    focus.call(".undo".into());
                                }
                            },
                            "Replace pipeline"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Canvas(mut studio: Studio, mut expanded: Signal<bool>) -> Element {
    let mut dropping = use_signal(|| None);
    let preview = studio.preview.read();
    let busy = preview.busy;
    rsx! {
        section {
            class: "panel preview relative",
            class: if expanded() && preview.source.is_some() { "expanded" },
            role: expanded().then_some("dialog"),
            aria_modal: expanded().then_some("true"),
            aria_label: "Image preview",
            "data-dropping": dropping.read().is_some().then_some(""),
            ondragenter: move |event| browser::file_drag(event, dropping),
            ondragover: move |event| browser::file_drag(event, dropping),
            ondragleave: move |event| { if browser::left_preview(event) { dropping.set(None); } },
            ondrop: move |event| {
                event.prevent_default();
                dropping.set(None);
                studio.upload(event.data_transfer().files());
            },
            if let Some(source) = &preview.source {
                ImagePreview { key: "{source.photo.url}", studio, expanded }
            } else {
                div { class: "stage empty-stage grid place-items-center",
                    onmounted: move |_| expanded.set(false),
                    div { class: "empty-image",
                        icon::ImageUp { size: 36 }
                        h2 { if busy { "Loading image…" } else { "Drop an image here" } }
                        p { "PNG, JPEG or WebP · Up to 32 MB" }
                        Upload { studio, primary: true }
                        button {
                            class: "try-sample mx-auto mt-3.5 block text-[13px] font-[550] text-accent hover:underline", disabled: busy,
                            onclick: move |_| studio.sample(),
                            "Try sample image"
                        }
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
        if let Some(change) = &preview.confirmation {
            dialog {
                class: "chooser confirm-image",
                aria_labelledby: "confirm-title",
                aria_describedby: "confirm-detail",
                onmounted: browser::show_modal,
                oncancel: move |_| studio.confirm_image(false),
                h2 { id: "confirm-title",
                    match change {
                        ImageChange::Remove => "Remove image?",
                        ImageChange::Replace(_) => "Replace image?",
                    }
                }
                p { id: "confirm-detail", class: "mt-2 mb-5 text-secondary",
                    "You haven’t downloaded the current result. Your pipeline will be kept."
                }
                div { class: "flex justify-end gap-2",
                    button { class: "btn", onclick: move |_| studio.confirm_image(false), "Cancel" }
                    button { class: "btn btn-error", onclick: move |_| studio.confirm_image(true),
                        match change {
                            ImageChange::Remove => "Remove image",
                            ImageChange::Replace(_) => "Replace image",
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Upload(studio: Studio, primary: bool) -> Element {
    rsx! {
        label {
            class: "btn file-button", class: if primary { "btn-primary" },
            title: "Choose or drop a PNG, JPEG or WebP (up to 32 MB)",
            icon::Upload { size: 17 }
            "Upload image"
            input {
                r#type: "file",
                disabled: studio.preview.read().busy,
                accept: "image/jpeg,image/png,image/webp",
                aria_label: "Upload image",
                onclick: browser::reset_file,
                onchange: move |event| studio.upload(event.files()),
            }
        }
    }
}

#[component]
fn ImagePreview(mut studio: Studio, mut expanded: Signal<bool>) -> Element {
    let focus = browser::use_focus();
    let mut zoom = use_signal(|| 100);
    let mut viewport = use_signal(|| None::<viewport::Viewport>);
    let preview = studio.preview.read();
    let Some(source) = &preview.source else {
        return rsx! {};
    };
    let busy = preview.busy;
    let current = preview.current(&studio.editor.read());
    let output = preview.displayed();
    let original = preview.original;
    let shown = output.filter(|_| !original).unwrap_or(&source.photo);
    let name = &source.name;
    let details = source.photo.details();
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |(stem, _)| stem);
    let download = format!("{stem}-processed.{}", preview.format);

    rsx! {
        Fragment {
            div { class: "source flex items-center gap-3",
                img { class: "thumb h-11 w-12 object-cover", src: "{source.photo.url}", alt: "" }
                div { class: "min-w-0 flex-1",
                    h2 { class: "truncate", "{name}" }
                    p { "{details}" }
                }
                Upload { studio, primary: false }
                button {
                    class: "tool remove", title: "Remove image", aria_label: "Remove image",
                    disabled: busy,
                    onclick: move |_| studio.change_image(ImageChange::Remove),
                    icon::X { size: 18 }
                }
            }
            div {
                class: "stage",
                div { class: "viewport absolute inset-0 flex overflow-auto select-none",
                    onmounted: move |e| viewport.set(Some(viewport::Viewport::mount(e))),
                    onresize: move |_| { if let Some(view) = viewport.write().as_mut() { view.resize(); } },
                    onscroll: move |_| { if let Some(view) = viewport.write().as_mut() { view.scroll(); } },
                    onpointerdown: move |e| { if let Some(view) = viewport.write().as_mut() { view.start(e); } },
                    onpointermove: move |e| { if let Some(view) = viewport.peek().as_ref() { view.pan(e); } },
                    onlostpointercapture: move |_| { if let Some(view) = viewport.write().as_mut() { view.stop(); } },
                    div {
                        class: "frame relative m-auto flex-none",
                        onresize: move |_| { if let Some(view) = viewport.write().as_mut() { view.resize(); } },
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
                        id: "expand-preview",
                        aria_pressed: expanded(),
                        onclick: move |_| {
                            expanded.toggle();
                            focus.call("#expand-preview".into());
                        },
                        if expanded() {
                            icon::Minimize { size: 16 }
                        } else {
                            icon::Maximize { size: 16 }
                        }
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
                            class: "btn btn-neutral min-[561px]:h-[41px] min-[561px]:px-[19px]",
                            href: "{photo.url}",
                            download,
                            onclick: move |_| {
                                if let Some(output) = &mut studio.preview.write().rendered {
                                    output.downloaded = true;
                                }
                            },
                            icon::Download { size: 17 }
                            "Download"
                        }
                    } else {
                        button {
                            class: "btn btn-neutral min-[561px]:h-[41px] min-[561px]:px-[19px]",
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
