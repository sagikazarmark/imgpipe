mod geometry;

use crate::{browser, model::Studio, worker::Session};
use dioxus::dioxus_core::Task;
use dioxus::{prelude::*, web::WebEventExt};
use dioxus_icons::lucide as icon;
use geometry::{Draft, Rect};
use gloo_timers::future::TimeoutFuture;
use imgpipe::{Pipeline, Step};
use imgpipe_protocol::{Reply, Request};
use std::rc::Rc;
use wasm_bindgen::JsCast;

struct Drag {
    id: i32,
    start: Rect,
    origin: [i32; 2],
    scale: [f64; 2],
    edge: Option<String>,
    delta: [f64; 2],
}

#[derive(Clone, Copy)]
struct Editor {
    draft: Signal<Draft>,
    session: Signal<Option<Rc<Session>>>,
    drag: Signal<Option<Drag>>,
    jobs: Signal<Vec<Option<Task>>>,
    finish: Callback<Result<Option<Step>, String>>,
}

impl Editor {
    async fn load(mut self, studio: Studio, index: usize) -> Result<(), String> {
        let session = studio
            .preview
            .peek()
            .source
            .as_ref()
            .ok_or("Choose an image first")?
            .client
            .session()?;
        let prefix = Pipeline::new(
            studio.editor.peek().rows[..index]
                .iter()
                .filter(|row| row.enabled)
                .map(|row| row.step.clone())
                .collect(),
        );
        let Reply::Pixels {
            bounds: [_, _, width, height],
            rgba,
        } = session
            .request(session.render(&prefix, "canvas"), |_| {})
            .await?
        else {
            return Err("Missing step input".into());
        };
        browser::paint("position-base", width, height, &rgba)?;
        let step = self.draft.peek().step.clone();
        self.draft.set(Draft::new(step, width, height));
        let count = self.draft.peek().boxes.len();
        for i in 0..count {
            self.rasterize(&session, i).await?;
        }
        self.session.set(Some(session));
        Ok(())
    }

    async fn rasterize(mut self, session: &Session, i: usize) -> Result<(), String> {
        let (request, [x, y, w, h]) = {
            let draft = self.draft.peek();
            let Step::Text(t) = &draft.step else {
                return Ok(());
            };
            (
                Request::Text {
                    json: serde_json::to_string(&t.boxes[i]).unwrap(),
                    size: draft.size.map(|v| v as u32),
                },
                draft.boxes[i].rect,
            )
        };
        let layer = match session.request(request, |_| {}).await? {
            Reply::Empty => None,
            Reply::Pixels {
                bounds: [left, top, width, height],
                rgba,
            } => {
                browser::paint(&format!("layer-{i}"), width, height, &rgba)?;
                Some([
                    (left as f64 - x) / w,
                    (top as f64 - y) / h,
                    width as f64 / w,
                    height as f64 / h,
                ])
            }
            _ => return Err("Missing text layer".into()),
        };
        self.draft.write().boxes[i].layer = layer;
        Ok(())
    }

    // Per-box tasks are scoped to this dialog. Moving an existing glyph layer
    // needs no worker call until release; resizing debounces fresh layout.
    fn refresh(mut self, delay: u32) {
        if !matches!(self.draft.peek().step, Step::Text(_)) {
            return;
        }
        let i = self.draft.peek().active;
        if let Some(task) = self.jobs.write()[i].take() {
            task.cancel();
        }
        self.jobs.write()[i] = Some(spawn(async move {
            if delay > 0 {
                TimeoutFuture::new(delay).await;
            }
            let Some(session) = self.session.peek().clone() else {
                return;
            };
            if let Err(e) = self.rasterize(&session, i).await {
                self.finish.call(Err(e));
            }
        }));
    }

    fn start(mut self, index: usize, event: PointerEvent) {
        let e = event.as_web_event();
        if self.drag.peek().is_some() || e.button() != 0 {
            return;
        }
        let Some(target) = e
            .target()
            .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let Some(selection) = target.closest(".selection").ok().flatten() else {
            return;
        };
        event.prevent_default();
        let _ = selection.unchecked_ref::<web_sys::HtmlElement>().focus();
        if selection.set_pointer_capture(e.pointer_id()).is_err() {
            return;
        }
        let bounds = selection
            .parent_element()
            .unwrap()
            .get_bounding_client_rect();
        self.draft.write().active = index;
        let draft = self.draft.peek();
        self.drag.set(Some(Drag {
            id: e.pointer_id(),
            start: draft.selected().rect,
            origin: [e.client_x(), e.client_y()],
            scale: [
                draft.size[0] / bounds.width(),
                draft.size[1] / bounds.height(),
            ],
            edge: target.get_attribute("data-edge"),
            delta: [0.; 2],
        }));
    }

    fn motion(mut self, event: PointerEvent) {
        let e = event.as_web_event();
        let mut state = self.drag.write();
        let Some(drag) = state.as_mut().filter(|d| d.id == e.pointer_id()) else {
            return;
        };
        let [sx, sy] = drag.scale;
        let dx = (e.client_x() - drag.origin[0]) as f64 * sx;
        let dy = (e.client_y() - drag.origin[1]) as f64 * sy;
        drag.delta = [dx, dy];
        if let Some(edge) = &drag.edge {
            self.draft
                .write()
                .resize(drag.start, edge, drag.delta, e.shift_key());
            drop(state);
            self.refresh(100);
        } else {
            let [x, y, w, h] = drag.start;
            self.draft.write().place(
                [x + dx, y + dy, w, h],
                (!e.alt_key()).then_some([6. * sx, 6. * sy]),
            );
        }
    }

    fn release(mut self, event: PointerEvent) {
        if self
            .drag
            .peek()
            .as_ref()
            .is_some_and(|d| d.id == event.pointer_id())
        {
            self.drag.set(None);
            self.draft.write().guides = [None; 2];
            self.refresh(0);
        }
    }

    fn nudge(mut self, event: KeyboardEvent) {
        let n = if event.modifiers().shift() { 10. } else { 1. };
        let [mut x, mut y, w, h] = self.draft.peek().selected().rect;
        match event.key() {
            Key::ArrowUp => y -= n,
            Key::ArrowDown => y += n,
            Key::ArrowLeft => x -= n,
            Key::ArrowRight => x += n,
            _ => return,
        }
        event.prevent_default();
        self.draft.write().place([x, y, w, h], None);
        self.refresh(80);
    }

    fn key(mut self, event: KeyboardEvent, down: bool) {
        if self.session.peek().is_none() {
            return;
        }
        if event.key() == Key::Tab && self.drag.peek().is_some() {
            event.prevent_default();
        } else if event.key() == Key::Shift && !event.is_auto_repeating() {
            if let Some(Drag {
                start,
                edge: Some(edge),
                delta,
                ..
            }) = &*self.drag.peek()
            {
                self.draft.write().resize(*start, edge, *delta, down);
            }
        } else if down && event.key() == Key::Enter {
            if let Some(el) = event
                .as_web_event()
                .target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            {
                if matches!(el.tag_name().as_str(), "SELECT" | "BUTTON") {
                    return;
                }
                let _ = el.blur();
            }
            event.prevent_default();
            self.apply();
        }
    }

    fn apply(self) {
        self.finish.call(Ok(Some(self.draft.peek().step.clone())));
    }
}

fn place([width, height]: [f64; 2], [x, y, w, h]: Rect) -> String {
    format!(
        "left:{}%;top:{}%;width:{}%;height:{}%",
        x * 100. / width,
        y * 100. / height,
        w * 100. / width,
        h * 100. / height
    )
}

#[component]
pub fn PositionEditor(
    studio: Studio,
    index: usize,
    finish: Callback<Result<Option<Step>, String>>,
) -> Element {
    let mut draft = use_signal(|| Draft::new(studio.editor.peek().rows[index].step.clone(), 1, 1));
    let state = draft.read();
    let count = state.boxes.len();
    let crop = matches!(state.step, Step::Crop(_));
    let editor = Editor {
        draft,
        finish,
        session: use_signal(|| None),
        drag: use_signal(|| None),
        jobs: use_signal(|| vec![None; count]),
    };
    let ready = editor.session.read().is_some();
    let [width, height] = state.size;
    let [vertical, horizontal] = state.guides;
    rsx! {
        dialog {
            class: "position-editor",
            aria_label: if crop { "Edit crop" } else { "Position text" },
            onmounted: move |event| async move {
                browser::show_modal(event);
                if let Err(e) = editor.load(studio, index).await { finish.call(Err(e)); }
            },
            oncancel: move |_| finish.call(Ok(None)),
            onkeydown: move |e| editor.key(e, true),
            onkeyup: move |e| editor.key(e, false),
            div { class: "position-bar flex items-center gap-2",
                if crop { icon::Crop { size: 19 } h2 { "Edit crop" } }
                else { icon::Type { size: 19 } h2 { "Position text" } }
                span { class: "position-source pl-2", if ready { "Step input · {width} × {height} px" } }
                button { class: "btn ml-auto", id: "cancel-position", onclick: move |_| finish.call(Ok(None)), "Cancel" }
                button { class: "btn btn-primary h-[39px] px-6 max-[821px]:px-3.5", id: "apply-position", disabled: !ready, onclick: move |_| editor.apply(), "Apply" }
            }
            div { class: "position-stage grid flex-1 place-items-center p-6 text-white",
                if !ready { span { class: "loading loading-spinner" } }
                div { class: "position-frame relative touch-none overflow-clip select-none", hidden: !ready, style: "--ratio:{width}/{height}",
                    class: if state.fixed { "fixed-size" },
                    canvas { class: "absolute inset-0 size-full", id: "position-base" }
                    if !crop {
                        div { class: "absolute inset-0",
                            for (i,b) in state.boxes.iter().enumerate() {
                                canvas { class: "absolute max-w-none", id: "layer-{i}", hidden: b.layer.is_none(),
                                    style: b.layer.map(|[dx,dy,dw,dh]| {
                                        let [x,y,w,h] = b.rect;
                                        place(state.size, [x+dx*w,y+dy*h,dw*w,dh*h])
                                    }),
                                }
                            }
                        }
                    }
                    if ready {
                        for (i,b) in state.boxes.iter().enumerate() {
                            div {
                                class: "selection absolute cursor-move", class: if crop { "crop-selection" },
                                class: if state.active == i { "selected" },
                                style: place(state.size, b.rect),
                                tabindex: 0, role: "group",
                                aria_label: if crop { "Crop selection" } else { "Text box {i+1}" },
                                onmounted: move |e| async move { if i == 0 { let _ = e.set_focus(true).await; } },
                                onfocus: move |_| {
                                    if editor.drag.peek().is_none() {
                                        draft.write().active = i;
                                    }
                                },
                                onpointerdown: move |e| editor.start(i,e),
                                onpointermove: move |e| editor.motion(e),
                                onlostpointercapture: move |e| editor.release(e),
                                onkeydown: move |e| editor.nudge(e),
                                for edge in ["nw", "n", "ne", "e", "se", "s", "sw", "w"] {
                                    i { "data-edge": edge }
                                }
                            }
                        }
                    }
                    div { class: "guide vertical", hidden: vertical.is_none(), left: "{vertical.unwrap_or(0)}%" }
                    div { class: "guide horizontal", hidden: horizontal.is_none(), top: "{horizontal.unwrap_or(0)}%" }
                }
            }
            fieldset { class: "position-tools grid grid-cols-5 gap-3.5 px-5 pt-4 pb-2.5", disabled: !ready,
                if crop {
                    label { "Aspect ratio"
                        select { class: "select", id: "crop-ratio", onchange: move |e| draft.write().preset(&e.value()),
                            for mode in ["Free", "Original", "1:1", "4:3", "3:2", "16:9", "Fixed size"] {
                                option { "{mode}" }
                            }
                        }
                    }
                } else {
                    label { "Text box"
                        select { class: "select", id: "box-choice", value: "{state.active}",
                            disabled: editor.drag.read().is_some(),
                            onchange: move |e| draft.write().active = e.value().parse().unwrap_or(0),
                            for i in 0..count { option { value: "{i}", "Box {i+1}" } }
                        }
                    }
                }
                for (i,name) in ["Left", "Top", "Width", "Height"].into_iter().enumerate() {
                    div { class: "position-field",
                        label { r#for: "rect-{name}", "{name}" }
                        div { class: "flex",
                            input { class: "input", id: "rect-{name}", r#type: "number", step: "any",
                                value: "{state.value(i)}",
                                min: if i < 2 { "0" } else if state.selected().percent[i] { "0.00001" } else { "1" },
                                max: if state.selected().percent[i] { "100" } else { "{state.size[i%2]}" },
                                onchange: move |e| {
                                    if let Ok(value) = e.value().parse() {
                                        draft.write().field(i, value);
                                        editor.refresh(0);
                                    }
                                },
                            }
                            select { class: "select", aria_label: "{name} unit", disabled: state.fixed && i >= 2,
                                value: if state.selected().percent[i] { "%" } else { "px" },
                                onchange: move |e| draft.write().unit(i, e.value() == "%"),
                                option { "px" } option { "%" }
                            }
                        }
                    }
                }
            }
            p { class: "position-hint px-5 pb-3.5",
                if crop { "Hold Shift while resizing to keep the crop ratio. " }
                "Alt bypasses snapping. Arrow keys nudge by 1 px, Shift + arrows by 10 px."
            }
        }
    }
}
