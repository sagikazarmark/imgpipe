use crate::{browser, protocol::Reply, worker::Client};
use dioxus::dioxus_core::{Task, spawn_forever};
use dioxus::html::FileData;
use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use imgpipe::{Pipeline, Step, config::PipelineFile};
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub struct Row {
    pub step: Step,
    pub enabled: bool,
    pub expanded: bool,
}

impl Row {
    pub fn new(step: Step) -> Self {
        Self {
            step,
            enabled: true,
            expanded: true,
        }
    }
}

#[derive(Default)]
pub struct Editor {
    pub rows: Vec<Row>,
    file: PipelineFile,
}

impl Editor {
    pub fn import(text: &str) -> Result<Self, String> {
        let mut file: PipelineFile =
            serde_json::from_str(text).map_err(|e| format!("Invalid pipeline: {e}"))?;
        let rows = file
            .pipeline
            .steps
            .drain(..)
            .map(|step| Row {
                expanded: false,
                ..Row::new(step)
            })
            .collect();
        Ok(Self { rows, file })
    }

    pub fn pipeline(&self) -> Pipeline {
        Pipeline::new(
            self.rows
                .iter()
                .filter(|row| row.enabled)
                .map(|row| row.step.clone())
                .collect(),
        )
    }

    pub fn matches(&self, pipeline: &Pipeline) -> bool {
        self.rows
            .iter()
            .filter(|row| row.enabled)
            .map(|row| &row.step)
            .eq(&pipeline.steps)
    }

    pub fn export(&self) -> Result<(), String> {
        let mut file = self.file.clone();
        file.pipeline = self.pipeline();
        browser::download_pipeline(&serde_json::to_string_pretty(&file).unwrap())
            .map_err(browser::error)
    }

    pub fn has_outputs(&self) -> bool {
        !self.file.outputs.is_empty()
    }

    pub fn reorder(&mut self, from: usize, to: usize) {
        if from < self.rows.len() && to < self.rows.len() {
            let row = self.rows.remove(from);
            self.rows.insert(to, row);
        }
    }
}

pub struct Photo {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub size: u64,
    pub painted: bool,
}

impl Photo {
    pub fn from_blob(
        blob: &web_sys::Blob,
        width: u32,
        height: u32,
        painted: bool,
    ) -> Result<Self, String> {
        Ok(Self {
            url: web_sys::Url::create_object_url_with_blob(blob).map_err(browser::error)?,
            width,
            height,
            size: blob.size() as u64,
            painted,
        })
    }

    pub fn details(&self) -> String {
        if self.url.is_empty() {
            return format!("{} × {} px  ·  Encoding…", self.width, self.height);
        }
        let size = if self.size >= 1 << 20 {
            format!("{:.1} MB", self.size as f64 / 1048576.)
        } else {
            format!("{} KB", self.size.div_ceil(1024))
        };
        format!("{} × {} px  ·  {size}", self.width, self.height)
    }
}

impl Drop for Photo {
    fn drop(&mut self) {
        if self.url.starts_with("blob:") {
            let _ = web_sys::Url::revoke_object_url(&self.url);
        }
    }
}

pub struct Preview {
    pub source: Option<Source>,
    pub confirmation: Option<ImageChange>,
    pub rendered: Option<Output>,
    pub interim: Option<Photo>,
    pub format: String,
    pub original: bool,
    pub busy: bool,
    pub auto: bool,
    timer: Option<Task>,
    queued: bool,
}

pub struct Source {
    pub name: String,
    pub photo: Photo,
    pub client: Rc<Client>,
}

pub enum ImageChange {
    Remove,
    Replace(Source),
}

pub struct Output {
    pipeline: Pipeline,
    format: String,
    pub photo: Photo,
    pub downloaded: bool,
}

impl Preview {
    pub fn current(&self, editor: &Editor) -> bool {
        self.rendered
            .as_ref()
            .is_some_and(|result| self.format == result.format && editor.matches(&result.pipeline))
    }

    pub fn displayed(&self) -> Option<&Photo> {
        self.interim
            .as_ref()
            .or_else(|| self.rendered.as_ref().map(|r| &r.photo))
    }

    pub fn pending(&self) -> bool {
        self.busy || self.timer.is_some() || self.queued
    }
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            source: None,
            confirmation: None,
            rendered: None,
            interim: None,
            format: "png".into(),
            original: false,
            busy: false,
            auto: true,
            timer: None,
            queued: false,
        }
    }
}

async fn process(
    client: Rc<Client>,
    pipeline: &Pipeline,
    format: &str,
    mut studio: Studio,
) -> Result<Photo, String> {
    let session = client.session()?;
    let mut painted = false;
    let result = session
        .request(session.render(pipeline, format), |reply| {
            let Reply::Pixels {
                bounds: [_, _, width, height],
                rgba,
            } = reply
            else {
                return;
            };
            if !studio.matches(pipeline, format)
                || browser::paint("lossless-preview", width, height, &rgba).is_err()
            {
                return;
            }
            painted = true;
            let mut state = studio.preview.write();
            // Keep the last good blob as a fallback if encoding fails.
            if let Some(last) = &mut state.rendered {
                last.photo.painted = false;
            }
            state.interim = Some(Photo {
                url: String::new(),
                width,
                height,
                size: 0,
                painted,
            });
        })
        .await?;
    match result {
        Reply::Output {
            width,
            height,
            blob,
        } => Photo::from_blob(&blob, width, height, painted),
        _ => Err("Missing encoded image".into()),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Studio {
    pub editor: Signal<Editor>,
    pub preview: Signal<Preview>,
    pub error: Signal<Option<String>>,
}

impl Studio {
    fn matches(self, pipeline: &Pipeline, format: &str) -> bool {
        self.preview.peek().format == format && self.editor.peek().matches(pipeline)
    }

    pub fn edit(mut self, edit: impl FnOnce(&mut Editor)) {
        edit(&mut self.editor.write());
        self.changed(0);
    }

    pub fn setting(mut self, index: usize, step: Step) {
        let mut editor = self.editor.write();
        let row = &mut editor.rows[index];
        if row.step == step {
            return;
        }
        let delay = match (&row.step, &step) {
            (_, Step::Adjust(_)) => 150,
            (Step::Sharpen(a), Step::Sharpen(b)) if a.threshold == b.threshold => 150,
            (Step::Text(a), Step::Text(b))
                if a.boxes.iter().zip(&b.boxes).any(|(a, b)| a.size != b.size) =>
            {
                150
            }
            (_, Step::Rotate(_) | Step::Flip(_)) => 0,
            _ => 300,
        };
        row.step = step;
        if row.enabled {
            drop(editor);
            self.changed(delay);
        }
    }

    pub fn changed(mut self, delay: u32) {
        self.error.set(None);
        if let Some(timer) = self.preview.write().timer.take() {
            timer.cancel();
        }
        self.preview.write().queued = false;
        if self.preview.peek().source.is_none()
            || !self.preview.peek().auto
            || self.preview.peek().current(&self.editor.peek())
        {
            return;
        }
        if delay == 0 {
            self.render();
        } else {
            let timer = spawn(async move {
                TimeoutFuture::new(delay).await;
                self.preview.write().timer = None;
                self.render();
            });
            self.preview.write().timer = Some(timer);
        }
    }

    pub fn render(mut self) {
        if self.preview.peek().current(&self.editor.peek()) {
            return;
        }
        if self.preview.peek().busy || self.preview.peek().confirmation.is_some() {
            self.preview.write().queued = true;
            return;
        }
        self.error.set(None);
        let pipeline = self.editor.peek().pipeline();
        let Some(client) = self
            .preview
            .peek()
            .source
            .as_ref()
            .map(|s| s.client.clone())
        else {
            return;
        };
        let format = self.preview.peek().format.clone();
        self.preview.write().busy = true;
        // The upload control that initiated this render may just have unmounted.
        spawn_forever(async move {
            let result = process(client, &pipeline, &format, self).await;
            let relevant = self.matches(&pipeline, &format);
            let mut preview = self.preview.write();
            preview.busy = false;
            let displayed = preview.interim.take().is_some();
            if relevant || (displayed && result.is_ok() && !preview.current(&self.editor.peek())) {
                match result {
                    Ok(photo) => {
                        preview.rendered = Some(Output {
                            pipeline,
                            format,
                            photo,
                            downloaded: false,
                        })
                    }
                    Err(e) => self.error.set(Some(e)),
                }
            }
            // Only one job may touch the worker. A burst of changes while
            // busy requests one follow-up, using the latest editor state.
            let again = std::mem::take(&mut preview.queued);
            drop(preview);
            if again && !relevant {
                self.render();
            }
        });
    }

    pub fn upload(mut self, files: Vec<FileData>) {
        if self.preview.peek().busy || self.preview.peek().confirmation.is_some() {
            return;
        }
        let Some(file) = files.first() else { return };
        let Some(blob) = file.inner().downcast_ref::<web_sys::File>() else {
            return;
        };
        if !matches!(
            blob.type_().as_str(),
            "image/png" | "image/jpeg" | "image/webp"
        ) || file.size() > 32 << 20
        {
            self.error
                .set(Some("Choose a PNG, JPEG or WebP image up to 32 MB.".into()));
            return;
        }
        self.load(file.name(), Some(blob.clone().into()));
    }

    pub fn sample(self) {
        self.load("alpine-lake.jpg".into(), None);
    }

    fn load(mut self, name: String, upload: Option<web_sys::Blob>) {
        self.error.set(None);
        self.preview.write().busy = true;
        spawn(async move {
            let result = browser::inspect(name, upload).await;
            self.preview.write().busy = false;
            match result {
                Ok(source) => self.change_image(ImageChange::Replace(source)),
                Err(e) => {
                    self.resume_preview();
                    self.error.set(Some(e));
                }
            }
        });
    }

    pub fn change_image(mut self, change: ImageChange) {
        let preview = self.preview.peek();
        let confirm = preview
            .rendered
            .as_ref()
            .is_some_and(|output| !output.downloaded || !preview.current(&self.editor.peek()));
        drop(preview);
        if confirm {
            self.preview.write().confirmation = Some(change);
        } else {
            self.apply_image(change);
        }
    }

    pub fn confirm_image(mut self, discard: bool) {
        let Some(change) = self.preview.write().confirmation.take() else {
            return;
        };
        if discard {
            self.apply_image(change);
        } else {
            self.resume_preview();
        }
    }

    fn resume_preview(mut self) {
        if std::mem::take(&mut self.preview.write().queued) {
            self.render();
        }
    }

    fn apply_image(mut self, change: ImageChange) {
        let mut preview = self.preview.write();
        preview.source = match change {
            ImageChange::Remove => None,
            ImageChange::Replace(source) => Some(source),
        };
        preview.rendered = None;
        drop(preview);
        self.changed(0);
    }
}
