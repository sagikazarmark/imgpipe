use crate::model::Studio;
use dioxus::prelude::*;
use dioxus_icons::lucide as icon;
use imgpipe::{Pipeline, Step};

/// A modal owns the draft until Apply. The regular preview, including its
/// zoom, scroll position and selected view, stays mounted behind it.
#[component]
pub fn PositionEditor(
    studio: Studio,
    index: usize,
    finish: Callback<Result<Option<Step>, String>>,
) -> Element {
    let editor = studio.editor.read();
    let step = &editor.rows[index].step;
    let crop = matches!(step, Step::Crop(_));
    let count = match step {
        Step::Text(t) => t.boxes.len(),
        _ => 1,
    };
    rsx! {
        dialog {
            class: "position-editor",
            aria_label: if crop { "Edit crop" } else { "Position text" },
            onmounted: move |_| async move {
                finish.call(position(studio, index).await);
            },
            div { class: "position-bar flex items-center gap-2",
                if crop { icon::Crop { size: 19 } h2 { "Edit crop" } }
                else { icon::Type { size: 19 } h2 { "Position text" } }
                span { class: "position-source" }
                button { class: "btn ml-auto", id: "cancel-position", "Cancel" }
                button { class: "btn primary", id: "apply-position", disabled: true, "Apply" }
            }
            div { class: "position-stage",
                span { class: "loading loading-spinner" }
                div { class: "position-frame", hidden: true,
                    canvas { class: "position-base" }
                    div { class: "position-layers" }
                    for i in 0..count {
                        div {
                            class: "selection", class: if crop { "crop-selection" },
                            tabindex: 0, role: "group",
                            aria_label: if crop { "Crop selection" } else { "Text box {i+1}" },
                            for edge in ["nw", "n", "ne", "e", "se", "s", "sw", "w"] {
                                i { "data-edge": edge }
                            }
                        }
                    }
                    div { class: "guide vertical", hidden: true }
                    div { class: "guide horizontal", hidden: true }
                }
            }
            fieldset { class: "position-tools", disabled: true,
                if crop {
                    label { "Aspect ratio"
                        select { class: "select", id: "crop-ratio",
                            for mode in ["Free", "Original", "1:1", "4:3", "3:2", "16:9", "Fixed size"] {
                                option { "{mode}" }
                            }
                        }
                    }
                } else {
                    label { "Text box"
                        select { class: "select", id: "box-choice",
                            for i in 0..count { option { value: "{i}", "Box {i+1}" } }
                        }
                    }
                }
                for name in ["Left", "Top", "Width", "Height"] {
                    div { class: "position-field",
                        label { r#for: "rect-{name}", "{name}" }
                        div { class: "flex",
                            input { class: "input", id: "rect-{name}", r#type: "number", step: "any" }
                            select { class: "select", aria_label: "{name} unit",
                                option { "px" } option { "%" }
                            }
                        }
                    }
                }
            }
            p { class: "position-hint",
                if crop { "Hold Shift while resizing to keep the crop ratio. " }
                "Alt bypasses snapping. Arrow keys nudge by 1 px, Shift + arrows by 10 px."
            }
        }
    }
}

async fn position(studio: Studio, index: usize) -> Result<Option<Step>, String> {
    let js = document::eval(include_str!("position.js"));
    {
        let editor = studio.editor.peek();
        let prefix = Pipeline::new(
            editor.rows[..index]
                .iter()
                .filter(|row| row.enabled)
                .map(|row| row.step.clone())
                .collect(),
        );
        let json = serde_json::to_string(&prefix).map_err(|e| e.to_string())?;
        let preview = studio.preview.peek();
        let source = preview.source.as_ref().ok_or("Choose an image first")?;
        js.send((&source.photo.url, json, &editor.rows[index].step))
            .map_err(|e| e.to_string())?;
    }
    js.join().await.map_err(|e| e.to_string())?
}
