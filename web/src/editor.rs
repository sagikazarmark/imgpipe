use crate::{
    components::{
        button::{Button, ButtonColor},
        loading::Loading,
    },
    model::{Row, Studio},
    position::PositionEditor,
    settings::Settings,
};
use dioxus::prelude::*;
use dioxus_icons::lucide as icon;
use imgpipe::{
    Step,
    overlay::{FontSize, TextBox, TextStep},
    steps::*,
};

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
        span { class: "tile {step.op()} grid size-8 place-items-center rounded-lg", {glyph} }
        "{label}"
    }
}

#[component]
pub fn Sidebar(
    mut studio: Studio,
    importing: bool,
    mut positioning: Signal<Option<usize>>,
    inert: bool,
) -> Element {
    let mut editor = studio.editor;
    let mut picker = use_signal(|| false);
    let mut drag = use_signal(|| None::<usize>);
    let mut target = use_signal(|| None::<usize>);
    let focus = crate::browser::use_focus();
    let mut announcement = use_signal(String::new);
    let mut close_picker = move || {
        picker.set(false);
        focus.call(".add".into());
    };
    let preview = studio.preview.read();
    let empty = preview.source.is_none();
    let busy = preview.busy;
    let current = preview.current(&editor.read());
    let count = editor.read().rows.len();
    let invalid = editor
        .read()
        .rows
        .iter()
        .position(|row| row.enabled && row.invalid());
    rsx! {
        aside { class: "panel sidebar",
            inert: inert.then_some(""),
            div { class: "pipeline-title flex items-center gap-2.5",
                icon::Workflow { size: 20 }
                h2 { "Pipeline" }
                span { class: "badge", "{count}" }
                button {
                    class: "clear ml-auto flex items-center gap-1.5",
                    disabled: !editor.read().has_draft(),
                    onclick: move |_| {
                        editor.write().clear();
                        studio.changed(0);
                        focus.call(".undo".into());
                    },
                    icon::Trash { size: 15 }
                    "Clear"
                }
            }
            span { class: "sr-only", role: "status", "{announcement}" }
            if let Some(label) = editor.read().undo_label() {
                button {
                    class: "undo flex items-center gap-1.5",
                    onclick: move |_| {
                        let restored = editor.write().undo();
                        studio.changed(0);
                        focus.call(restored.map_or_else(|| ".add".into(), |id| format!("#step-{id} .grip")));
                    },
                    icon::Undo2 { size: 15 }
                    "{label}"
                }
            }
            div { class: "steps flex flex-1 flex-col overflow-y-auto pb-4", class: if drag().is_some() { "reordering" },
                if editor.read().has_outputs() {
                    p { "Only shared steps run here. Output variants are preserved in exported JSON." }
                }
                for (i, row) in editor.read().rows.iter().enumerate() {
                    article {
                        class: "step-card",
                        key: "{row.id}",
                        id: "step-{row.id}",
                        class: if row.expanded { "open" },
                        onmounted: move |event| {
                            if editor.peek().rows.get(i).is_some_and(|row| row.expanded) {
                                crate::browser::reveal_step(event);
                            }
                        },
                        class: if !row.enabled { "muted" },
                        class: if drag() == Some(i) { "moving" },
                        class: if target() == Some(i) && drag().is_some_and(|from| from > i) { "insert-before" },
                        class: if target() == Some(i) && drag().is_some_and(|from| from < i) { "insert-after" },
                        ondragover: move |event| {
                            event.prevent_default();
                            if drag().is_some() {
                                event.data_transfer().set_drop_effect("move");
                                if target() != Some(i) { target.set(Some(i)); }
                            }
                        },
                        ondragleave: move |_| {
                            if target() == Some(i) { target.set(None); }
                        },
                        ondrop: move |event| {
                            event.prevent_default();
                            if let Some(from) = drag().filter(|&from| from != i) {
                                studio.edit(|e| e.reorder(from, i));
                            }
                            drag.set(None);
                            target.set(None);
                        },
                        div { class: "step-head flex items-center pr-1.5",
                            button {
                                class: "grip py-3 pl-2.5",
                                draggable: true,
                                title: "Drag or use arrow keys to reorder",
                                aria_label: "Reorder {row.step.op()}, step {i + 1} of {count}",
                                ondragstart: move |event| {
                                    event.data_transfer().set_effect_allowed("move");
                                    drag.set(Some(i));
                                },
                                ondragend: move |_| {
                                    drag.set(None);
                                    target.set(None);
                                },
                                onkeydown: move |event| {
                                    let to = match event.key() {
                                        Key::ArrowUp => i.saturating_sub(1),
                                        Key::ArrowDown => i + 1,
                                        _ => return,
                                    };
                                    event.prevent_default();
                                    if to == i || to >= count { return; }
                                    let id = editor.peek().rows[i].id;
                                    studio.edit(|e| e.reorder(i, to));
                                    focus.call(format!("#step-{id} .grip"));
                                    let op = editor.peek().rows[to].step.op();
                                    announcement.set(format!("Moved {op} to position {} of {count}.", to + 1));
                                },
                                icon::GripVertical { size: 17 }
                            }
                            button {
                                class: "step-name flex flex-1 items-center gap-2.5 font-semibold",
                                aria_expanded: row.expanded,
                                onclick: move |_| editor.write().rows[i].expanded ^= true,
                                {step_title(&row.step)}
                                if row.invalid() && !row.expanded {
                                    span { class: "field-error", "Check size" }
                                }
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
                                onchange: move |_| studio.edit(|e| e.rows[i].enabled ^= true),
                            }
                            button {
                                class: "tool remove",
                                title: "Remove {row.step.op()}",
                                onclick: move |_| {
                                    editor.write().remove(i);
                                    studio.changed(0);
                                    focus.call(".undo".into());
                                },
                                icon::X { size: 17 }
                            }
                        }
                        if row.expanded {
                            if matches!(&row.step, Step::Crop(_)) || matches!(&row.step, Step::Text(t) if !t.boxes.is_empty()) {
                                div { class: "edit-position px-4 pb-3.5",
                                    Button {
                                        class: "h-[35px] w-full border-0 bg-none bg-(--tint) text-accent",
                                        disabled: importing || empty || preview.pending() || invalid.is_some_and(|first| first <= i),
                                        onclick: move |_| positioning.set(Some(editor.peek().rows[i].id)),
                                        icon::Scan { size: 16 } "Edit on canvas"
                                    }
                                }
                            }
                            Settings {
                                row: row.clone(),
                                onsize: move |(field, input)| studio.set_size(i, field, input),
                                onchange: move |step| studio.setting(i, step),
                            }
                            div { class: "hidden gap-3 px-4.5 pb-3.5 text-xs pointer-coarse:flex",
                                button {
                                    disabled: i == 0,
                                    onclick: move |_| studio.edit(|e| e.reorder(i, i.saturating_sub(1))),
                                    "Move up"
                                }
                                button {
                                    disabled: i + 1 == count,
                                    onclick: move |_| studio.edit(|e| e.reorder(i, i + 1)),
                                    "Move down"
                                }
                            }
                        }
                    }
                }
                Button {
                    class: "add h-[45px] w-full border-[1.5px] border-dashed border-(--add-border) text-accent shadow-none hover:bg-none hover:bg-(--tint)",
                    onclick: move |_| picker.set(true),
                    icon::Plus { size: 18 }
                    "Add step"
                }
            }
            div { class: "run",
                label { class: "auto-preview flex cursor-pointer items-center justify-between font-semibold",
                    "Auto preview"
                    input {
                        class: "toggle toggle-sm", r#type: "checkbox", checked: preview.auto,
                        onchange: move |_| {
                            studio.preview.write().auto ^= true;
                            studio.changed(0);
                        }
                    }
                }
                div { class: "preview-status flex items-center gap-1.5", role: "status",
                    if let Some(index) = invalid {
                        "Check the dimensions in step {index + 1}."
                    } else if empty {
                        if busy { "Loading image…" } else { "Choose an image to preview the pipeline" }
                    } else if preview.pending() {
                        Loading { class: "size-3.5" }
                        if preview.interim.is_some() { "Encoding download…" } else { "Updating preview…" }
                    } else if current {
                        icon::Check { size: 15, "aria-hidden": "true" }
                        "Preview up to date"
                    } else if studio.error.read().is_some() {
                        "Preview failed"
                    } else { "Preview out of date" }
                }
                if !empty && (!preview.auto || (!current && !preview.pending())) {
                    Button {
                        color: ButtonColor::Primary,
                        class: "mt-3 w-full", disabled: busy || current || invalid.is_some(),
                        onclick: move |_| studio.render(),
                        icon::Play { size: 16, fill: "currentColor" } "Render preview"
                    }
                }
            }
        }
        if let Some(id) = positioning() && let Some(index) = editor.read().rows.iter().position(|row| row.id == id) {
            PositionEditor {
                key: "{id}",
                studio, index,
                finish: move |result: Result<Option<Step>, String>| {
                    positioning.set(None);
                    match result {
                        Ok(Some(step)) => {
                            if editor.write().apply_position(id, step) {
                                studio.changed(0);
                            }
                        }
                        Ok(None) => (),
                        Err(message) => studio.error.set(Some(message)),
                    }
                },
            }
        }
        if picker() {
            dialog {
                class: "chooser",
                aria_label: "Add step",
                onmounted: crate::browser::show_modal,
                oncancel: move |_| close_picker(),
                div { class: "flex items-center justify-between mb-4",
                    h2 { "Add step" }
                    button {
                        class: "tool",
                        title: "Close",
                        onclick: move |_| close_picker(),
                        icon::X { size: 18 }
                    }
                }
                div { class: "grid grid-cols-3 gap-2",
                    for step in choices() {
                        button {
                            class: "step-name flex flex-col items-center gap-2 rounded-lg border border-base-300 py-3 font-semibold",
                            onclick: {
                                let step = step.clone();
                                move |_| {
                                    let new_row = Row::new(step.clone());
                                    let id = new_row.id;
                                    studio.edit(|editor| {
                                        for row in &mut editor.rows {
                                            row.expanded = false;
                                        }
                                        editor.rows.push(new_row);
                                    });
                                    picker.set(false);
                                    focus.call(format!("#step-{id} :is(.edit-position button:enabled, .settings input, .settings select)"));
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
