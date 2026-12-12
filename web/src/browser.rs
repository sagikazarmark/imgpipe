use crate::model::{Photo, Source};
use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use gloo_timers::callback::Timeout;
use js_sys::{Array, Uint8ClampedArray};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, CanvasRenderingContext2d, HtmlCanvasElement, ImageBitmap, ImageData, Response, Url,
};

pub fn error(e: JsValue) -> String {
    e.as_string()
        .or_else(|| e.dyn_ref::<js_sys::Error>().map(|e| e.message().into()))
        .unwrap_or_else(|| "Browser operation failed".into())
}

pub fn show_modal(event: MountedEvent) {
    let dialog = event
        .as_web_event()
        .unchecked_into::<web_sys::HtmlDialogElement>();
    let _ = dialog.show_modal();
}

// Reordering can detach even a keyed node. Wait for the DOM commit (including
// removal of any modal) before restoring keyboard focus.
pub fn use_focus() -> Callback<String> {
    let mut target = use_signal(|| None::<String>);
    use_effect(move || {
        if let Some(selector) = target.read().as_deref()
            && let Some(element) = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| document.query_selector(selector).ok().flatten())
                .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = element.focus();
            // A moved grip may already have focus, in which case focus()
            // won't bring it back into the scrollable part of the sidebar.
            scroll_nearest(&element);
        }
    });
    use_callback(move |selector| target.set(Some(selector)))
}

pub fn reset_file(event: MouseEvent) {
    if let Some(input) = event
        .as_web_event()
        .target()
        .and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
    {
        input.set_value("");
    }
}

pub fn reveal_step(event: MountedEvent) {
    scroll_nearest(&event.as_web_event());
}

fn scroll_nearest(element: &web_sys::Element) {
    let options = web_sys::ScrollIntoViewOptions::new();
    options.set_block(web_sys::ScrollLogicalPosition::Nearest);
    element.scroll_into_view_with_scroll_into_view_options(&options);
}

pub fn file_drag(event: DragEvent, mut dropping: Signal<Option<Timeout>>) {
    let Some(transfer) = event.as_web_event().data_transfer() else {
        return;
    };
    if !transfer.types().includes(&"Files".into(), 0) {
        return;
    }
    event.prevent_default();
    transfer.set_drop_effect("copy");
    // Cancelled external drags don't always deliver dragleave.
    dropping.set(Some(Timeout::new(1000, move || dropping.set(None))));
}

pub fn left_preview(event: DragEvent) -> bool {
    !event
        .as_web_event()
        .related_target()
        .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|el| el.closest(".preview").ok().flatten().is_some())
}

pub fn paint(id: &str, width: u32, height: u32, pixels: &Uint8ClampedArray) -> Result<(), String> {
    let canvas = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .get_element_by_id(id)
        .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok())
        .ok_or("Canvas is unavailable")?;
    let context = canvas
        .get_context("2d")
        .map_err(error)?
        .ok_or("Canvas is unavailable")?
        .unchecked_into::<CanvasRenderingContext2d>();
    let image =
        ImageData::new_with_js_u8_clamped_array_and_sh(pixels, width, height).map_err(error)?;
    canvas.set_width(width);
    canvas.set_height(height);
    context.put_image_data(&image, 0., 0.).map_err(error)
}

pub async fn inspect(name: String, upload: Option<Blob>) -> Result<Source, String> {
    let window = web_sys::window().unwrap();
    let blob = match upload {
        Some(blob) => blob,
        None => {
            let response = JsFuture::from(window.fetch_with_str("/alpine-lake.jpg"))
                .await
                .map_err(error)?
                .unchecked_into::<Response>();
            if !response.ok() {
                return Err("Cannot load the sample image".into());
            }
            JsFuture::from(response.blob().map_err(error)?)
                .await
                .map_err(error)?
                .unchecked_into::<Blob>()
        }
    };
    let bitmap = JsFuture::from(window.create_image_bitmap_with_blob(&blob).map_err(error)?)
        .await
        .map_err(|_| "Cannot open this image")?
        .unchecked_into::<ImageBitmap>();
    let (width, height) = (bitmap.width(), bitmap.height());
    bitmap.close();
    if u64::from(width) * u64::from(height) > 32_000_000 {
        return Err("Choose an image up to 32 megapixels.".into());
    }
    Ok(Source {
        name,
        photo: Photo::from_blob(&blob, width, height, false)?,
        client: crate::worker::Client::new(blob),
    })
}

pub fn download_pipeline(json: &str) -> Result<(), JsValue> {
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/json");
    let blob = Blob::new_with_str_sequence_and_options(&Array::of1(&json.into()), &options)?;
    let link = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .create_element("a")?
        .unchecked_into::<web_sys::HtmlAnchorElement>();
    let url = Url::create_object_url_with_blob(&blob)?;
    link.set_href(&url);
    link.set_download("pipeline.json");
    link.click();
    gloo_timers::callback::Timeout::new(1000, move || {
        let _ = Url::revoke_object_url(&url);
    })
    .forget();
    Ok(())
}
