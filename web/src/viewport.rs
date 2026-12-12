use dioxus::{prelude::*, web::WebEventExt};
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

/// Keep the same image point centered as the viewport and frame change size.
pub struct Viewport {
    view: HtmlElement,
    frame: HtmlElement,
    size: [i32; 2],
    center: [f64; 2],
    drag: Option<(i32, i32, i32)>,
}

impl Viewport {
    pub fn mount(event: MountedEvent) -> Self {
        let view = event.as_web_event().unchecked_into::<HtmlElement>();
        let frame = view.first_element_child().unwrap().unchecked_into();
        let mut this = Self {
            view,
            frame,
            size: [0; 2],
            center: [0.5; 2],
            drag: None,
        };
        this.resize();
        this
    }

    fn dimensions(&self) -> [i32; 2] {
        [self.frame.offset_width(), self.frame.offset_height()]
    }

    pub fn scroll(&mut self) {
        // Ignore scroll offsets clamped automatically during a layout change.
        if self.size != self.dimensions() {
            return;
        }
        let view = &self.view;
        let [w, h] = self.size;
        if w > view.client_width() {
            self.center[0] =
                (view.scroll_left() as f64 + view.client_width() as f64 / 2.) / w as f64;
        }
        if h > view.client_height() {
            self.center[1] =
                (view.scroll_top() as f64 + view.client_height() as f64 / 2.) / h as f64;
        }
    }

    pub fn resize(&mut self) {
        self.size = self.dimensions();
        let [w, h] = self.size;
        let view = &self.view;
        if w <= view.client_width() {
            self.center[0] = 0.5;
        }
        if h <= view.client_height() {
            self.center[1] = 0.5;
        }
        view.scroll_to_with_x_and_y(
            w as f64 * self.center[0] - view.client_width() as f64 / 2.,
            h as f64 * self.center[1] - view.client_height() as f64 / 2.,
        );
        let overflow = view.scroll_width() > view.client_width()
            || view.scroll_height() > view.client_height();
        let _ = view.toggle_attribute_with_force("data-pannable", overflow);
    }

    pub fn start(&mut self, event: PointerEvent) {
        let e = event.as_web_event();
        if e.pointer_type() == "touch"
            || e.button() != 0
            || !self.view.has_attribute("data-pannable")
        {
            return;
        }
        if self.view.set_pointer_capture(e.pointer_id()).is_ok() {
            self.drag = Some((
                e.pointer_id(),
                self.view.scroll_left() + e.client_x(),
                self.view.scroll_top() + e.client_y(),
            ));
        }
    }

    pub fn pan(&self, event: PointerEvent) {
        let Some((id, left, top)) = self.drag else {
            return;
        };
        let e = event.as_web_event();
        if e.pointer_id() == id {
            self.view
                .scroll_to_with_x_and_y((left - e.client_x()) as f64, (top - e.client_y()) as f64);
        }
    }

    pub fn stop(&mut self) {
        self.drag = None;
    }
}
