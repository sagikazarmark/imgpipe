use crate::{
    components::{button::Button, loading::Loading},
    model::{Editor, Row, Studio},
    settings::Settings,
};
use dioxus::prelude::*;
use imgpipe::{
    Step,
    overlay::{FontSize, TextBox, TextStep},
    steps::*,
};
use lucide_dioxus as icon;

fn choices() -> Vec<Step> {
    vec![
        Step::Resize(Resize {
            width: Some(1024),
            ..Default::default()
        }),
        Step::Crop(Crop::new([10., 10., 80., 80.].map(Length::Percent))),
        Step::Rotate(Rotate::new(90)),
        Step::Flip(Flip::new(Axis::Horizontal)),
        Step::Pad(Pad {
            top: Length::Px(32),
            bottom: Length::Px(32),
            left: Length::Px(32),
            right: Length::Px(32),
            ..Default::default()
        }),
        Step::Trim(Trim::default()),
        Step::Adjust(Adjust::default()),
        Step::Sharpen(Sharpen::default()),
        Step::Text(TextStep::new(vec![TextBox::new(
            [0.05, 0.7, 0.9, 0.25],
            "Your text",
            ["anton"],
            FontSize::Fixed(0.1),
        )])),
    ]
}

fn step_title(step: &Step) -> Element {
    let (label, glyph) = match step {
        Step::Resize(_) => ("Resize", rsx!(icon::Scaling {})),
        Step::Crop(_) => ("Crop", rsx!(icon::Crop {})),
        Step::Rotate(_) => ("Rotate", rsx!(icon::RotateCw {})),
        Step::Flip(_) => ("Flip", rsx!(icon::ArrowLeftRight {})),
        Step::Pad(_) => ("Pad", rsx!(icon::Square {})),
        Step::Trim(_) => ("Trim", rsx!(icon::Scan {})),
        Step::Adjust(_) => ("Adjust", rsx!(icon::SlidersHorizontal {})),
        Step::Sharpen(_) => ("Sharpen", rsx!(icon::Triangle {})),
        Step::Text(_) => ("Text", rsx!(icon::Type {})),
        _ => return rsx!("{step.op()}"),
    };
    rsx! {
        span { class: "tile {step.op()}", {glyph} }
        "{label}"
    }
}

#[component]
pub fn Sidebar(mut studio: Studio) -> Element {
    let mut editor = studio.editor;
    let mut picker = use_signal(|| false);
    let mut drag = use_signal(|| None::<usize>);
    let busy = studio.preview.read().busy;
    let count = editor.read().rows.len();
    rsx! {
        aside { class: "panel sidebar",
            div { class: "pipeline-title flex items-center gap-2.5",
                icon::Workflow { size: 20 }
                h2 { "Pipeline" }
                span { class: "badge", "{count}" }
                button {
                    class: "clear ml-auto flex items-center gap-1.5",
                    disabled: count == 0,
                    onclick: move |_| {
                        editor.set(Editor::default());
                        studio.error.set(None);
                    },
                    icon::Trash { size: 15 }
                    "Clear"
                }
            }
            div { class: "steps flex flex-col",
                if editor.read().has_outputs() {
                    p { "Only shared steps run here. Output variants are preserved in exported JSON." }
                }
                for (i, row) in editor.read().rows.iter().enumerate() {
                    article {
                        class: "step-card",
                        key: "{i}-{row.step.op()}",
                        class: if row.expanded { "open" },
                        class: if !row.enabled { "muted" },
                        ondragover: move |event| event.prevent_default(),
                        ondrop: move |event| {
                            event.prevent_default();
                            if let Some(from) = drag() {
                                editor.write().reorder(from, i);
                            }
                            drag.set(None);
                        },
                        div { class: "step-head flex items-center",
                            button {
                                class: "grip",
                                draggable: true,
                                title: "Drag or use arrow keys to reorder",
                                ondragstart: move |_| drag.set(Some(i)),
                                ondragend: move |_| drag.set(None),
                                onkeydown: move |event| match event.key() {
                                    Key::ArrowUp => {
                                        event.prevent_default();
                                        editor.write().reorder(i, i.saturating_sub(1));
                                    }
                                    Key::ArrowDown => {
                                        event.prevent_default();
                                        editor.write().reorder(i, i + 1);
                                    }
                                    _ => {}
                                },
                                icon::GripVertical { size: 17 }
                            }
                            button {
                                class: "step-name flex flex-1 items-center gap-2.5",
                                aria_expanded: row.expanded,
                                onclick: move |_| editor.write().rows[i].expanded ^= true,
                                {step_title(&row.step)}
                                if row.expanded {
                                    icon::ChevronUp { size: 15 }
                                } else {
                                    icon::ChevronDown { size: 15 }
                                }
                            }
                            input {
                                class: "toggle toggle-sm",
                                r#type: "checkbox",
                                aria_label: "Enable {row.step.op()}",
                                checked: row.enabled,
                                onchange: move |_| editor.write().rows[i].enabled ^= true,
                            }
                            button {
                                class: "tool remove",
                                title: "Remove {row.step.op()}",
                                onclick: move |_| {
                                    editor.write().rows.remove(i);
                                },
                                icon::X { size: 17 }
                            }
                        }
                        if row.expanded {
                            Settings {
                                step: row.step.clone(),
                                onchange: move |step| editor.write().rows[i].step = step,
                            }
                            div { class: "reorder gap-3",
                                button {
                                    disabled: i == 0,
                                    onclick: move |_| editor.write().reorder(i, i.saturating_sub(1)),
                                    "Move up"
                                }
                                button {
                                    disabled: i + 1 == count,
                                    onclick: move |_| editor.write().reorder(i, i + 1),
                                    "Move down"
                                }
                            }
                        }
                    }
                }
                Button { class: "add w-full", onclick: move |_| picker.set(true),
                    icon::Plus { size: 18 }
                    "Add step"
                }
            }
            div { class: "run",
                Button {
                    class: "primary w-full",
                    disabled: busy,
                    onclick: move |_| studio.render(),
                    if busy {
                        Loading {}
                        "Processing…"
                    } else {
                        icon::Play { size: 16, fill: "currentColor" }
                        "Render preview"
                    }
                }
            }
        }
        if picker() {
            dialog {
                class: "chooser",
                onmounted: move |_| {
                    document::eval("document.querySelector('.chooser').showModal()");
                },
                onkeydown: move |event| {
                    if event.key() == Key::Escape {
                        picker.set(false)
                    }
                },
                div { class: "flex items-center justify-between mb-4",
                    h2 { "Add step" }
                    button {
                        class: "tool",
                        title: "Close",
                        onclick: move |_| picker.set(false),
                        icon::X { size: 18 }
                    }
                }
                div { class: "grid grid-cols-3 gap-2",
                    for step in choices() {
                        button {
                            class: "step-name flex flex-col items-center gap-2",
                            onclick: {
                                let step = step.clone();
                                move |_| {
                                    let mut editor = editor.write();
                                    for row in &mut editor.rows {
                                        row.expanded = false;
                                    }
                                    editor.rows.push(Row::new(step.clone()));
                                    picker.set(false);
                                    document::eval(
                                        "requestAnimationFrame(() => document.querySelector('.step-card.open')?.scrollIntoView({block:'nearest'}))",
                                    );
                                }
                            },
                            {step_title(&step)}
                        }
                    }
                }
            }
        }
    }
}
