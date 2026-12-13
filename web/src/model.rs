use crate::{browser, worker::Client};
use dioxus::dioxus_core::{Task, spawn_forever};
use dioxus::html::FileData;
use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use imgpipe::{
    Pipeline, Step,
    config::PipelineFile,
    steps::{Fit, Length},
};
use imgpipe_protocol::Reply;
use std::{
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
};

#[derive(Clone, PartialEq)]
pub struct SizeInput {
    pub value: String,
    pub percent: bool,
}

impl SizeInput {
    pub fn pixels(value: String) -> Self {
        Self {
            value,
            percent: false,
        }
    }

    fn parse(&self) -> Option<Length> {
        if self.percent {
            let n = self.value.parse::<f32>().ok()?;
            (n > 0. && n <= 100.).then_some(Length::Percent(n))
        } else {
            let n = self.value.parse::<u32>().ok()?;
            (n > 0).then_some(Length::Px(n))
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct Row {
    // Independent of the optional (and not necessarily unique) JSON step ID.
    pub id: usize,
    pub step: Step,
    pub enabled: bool,
    pub expanded: bool,
    pub invalid_sizes: [Option<SizeInput>; 3],
}

impl Row {
    pub fn new(step: Step) -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            step,
            enabled: true,
            expanded: true,
            invalid_sizes: Default::default(),
        }
    }

    pub fn invalid(&self) -> bool {
        self.invalid_sizes.iter().any(Option::is_some)
    }

    // Keep incomplete input in the editor, never in the worker's pipeline.
    pub fn set_size(&mut self, field: usize, input: SizeInput) {
        let Some(size) = input.parse() else {
            self.invalid_sizes[field] = Some(input);
            return;
        };
        match (&mut self.step, size) {
            (Step::Crop(p), size) => p.rect[field + 2] = size,
            (Step::Resize(p), Length::Px(px)) => {
                *[&mut p.width, &mut p.height, &mut p.max_long_side][field] = Some(px);
            }
            _ => return,
        }
        self.invalid_sizes[field] = None;
    }
}

enum Undo {
    Clear(Editor),
    Replace(Editor),
    Remove(usize, Row),
}

#[derive(Default)]
pub struct Editor {
    pub rows: Vec<Row>,
    file: PipelineFile,
    history: Vec<Undo>,
}

impl Editor {
    pub fn import(text: &str) -> Result<Self, String> {
        let mut file: PipelineFile = PipelineFile::parse_with_limits(
            text,
            &imgpipe_protocol::image_limits(),
            serde_json::from_str,
        )
        .map_err(|e| format!("Invalid pipeline: {e}"))?;
        for (index, step) in file.pipeline.steps.iter().enumerate() {
            if let Step::Crop(p) = step {
                for (name, value) in [("Width", p.rect[2]), ("Height", p.rect[3])] {
                    if match value {
                        Length::Px(n) => n == 0,
                        Length::Percent(n) => n <= 0. || n > 100.,
                    } {
                        return Err(format!(
                            "Step {}: {name} must be positive and percentages cannot exceed 100%.",
                            index + 1
                        ));
                    }
                }
            }
            if let Step::Resize(p) = step {
                let number = index + 1;
                for (field, size) in [
                    ("Width", p.width),
                    ("Height", p.height),
                    ("Long side", p.max_long_side),
                ] {
                    if size == Some(0) {
                        return Err(format!("Step {number}: {field} must be at least 1 px."));
                    }
                }
                let both = p.width.is_some() && p.height.is_some();
                if p.width.or(p.height).or(p.max_long_side).is_none() {
                    return Err(format!(
                        "Step {number}: Set a width, height or long side for Resize."
                    ));
                }
                if both && p.max_long_side.is_some() {
                    return Err(format!(
                        "Step {number}: Use a resize box or a long side, not both."
                    ));
                }
                if !both && p.fit != Fit::Contain {
                    return Err(format!(
                        "Step {number}: Set both width and height for this fit mode."
                    ));
                }
            }
        }
        let rows = file
            .pipeline
            .steps
            .drain(..)
            .map(|step| Row {
                expanded: false,
                ..Row::new(step)
            })
            .collect();
        Ok(Self {
            rows,
            file,
            history: Vec::new(),
        })
    }

    pub fn has_draft(&self) -> bool {
        !self.rows.is_empty() || self.has_outputs()
    }

    pub fn invalid(&self) -> bool {
        self.rows.iter().any(|row| row.enabled && row.invalid())
    }

    fn remember(&mut self, undo: Undo) {
        // Bound memory even across repeated imports of large files.
        if self.history.len() == 10 {
            self.history.remove(0);
        }
        self.history.push(undo);
    }

    pub fn clear(&mut self) {
        let previous = self.swap_draft(Self::default());
        self.remember(Undo::Clear(previous));
    }

    pub fn replace(&mut self, incoming: Self) {
        let previous = self.swap_draft(incoming);
        if previous.has_draft() || !self.history.is_empty() {
            self.remember(Undo::Replace(previous));
        }
    }

    fn swap_draft(&mut self, mut incoming: Self) -> Self {
        incoming.history = std::mem::take(&mut self.history);
        std::mem::replace(self, incoming)
    }

    pub fn remove(&mut self, index: usize) {
        let row = self.rows.remove(index);
        self.remember(Undo::Remove(index, row));
    }

    pub fn apply_position(&mut self, id: usize, step: Step) -> bool {
        let Some(row) = self.rows.iter_mut().find(|row| row.id == id) else {
            return false;
        };
        if row.step == step {
            return false;
        }
        row.step = step;
        self.history.clear();
        true
    }

    pub fn undo_label(&self) -> Option<&'static str> {
        Some(match self.history.last()? {
            Undo::Clear(_) => "Undo clear",
            Undo::Replace(_) => "Undo replacement",
            Undo::Remove(..) => "Undo removal",
        })
    }

    pub fn undo(&mut self) -> Option<usize> {
        match self.history.pop()? {
            Undo::Clear(previous) | Undo::Replace(previous) => {
                self.swap_draft(previous);
                self.rows.first().map(|row| row.id)
            }
            Undo::Remove(index, row) => {
                let id = row.id;
                self.rows.insert(index, row);
                Some(id)
            }
        }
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
        !self.invalid()
            && self
                .rows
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
        // Undo must never overwrite edits made after the destructive action.
        let mut editor = self.editor.write();
        editor.history.clear();
        edit(&mut editor);
        drop(editor);
        self.changed(0);
    }

    pub fn set_size(mut self, index: usize, field: usize, input: SizeInput) {
        let mut editor = self.editor.write();
        editor.history.clear();
        let row = &mut editor.rows[index];
        row.set_size(field, input);
        if row.enabled {
            drop(editor);
            self.changed(300);
        }
    }

    pub fn setting(mut self, index: usize, step: Step) {
        let mut editor = self.editor.write();
        if editor.rows[index].step == step {
            return;
        }
        editor.history.clear();
        let row = &mut editor.rows[index];
        if let Step::Resize(p) = &step {
            for (draft, size) in
                row.invalid_sizes
                    .iter_mut()
                    .zip([p.width, p.height, p.max_long_side])
            {
                if size.is_none() {
                    *draft = None;
                }
            }
        }
        let delay = match (&row.step, &step) {
            (_, Step::Adjust(_)) => 150,
            (Step::Sharpen(a), Step::Sharpen(b)) if a.threshold == b.threshold => 150,
            (Step::Text(a), Step::Text(b))
                if a.boxes
                    .iter()
                    .zip(&b.boxes)
                    .any(|(a, b)| a.size != b.size || a.stroke != b.stroke) =>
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
            || self.editor.peek().invalid()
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
        if self.editor.peek().invalid() || self.preview.peek().current(&self.editor.peek()) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consecutive_destructive_actions_restore_the_entire_draft() {
        let mut editor = Editor::import(
            r#"{"version":1,"steps":[
                {"op":"resize","width":500,"id":"a"},
                {"op":"resize","width":800,"id":"a"},
                {"op":"rotate","degrees":90}],
                "outputs":[{"name":"thumb.png","format":"png",
                    "tail":[{"op":"resize","max_long_side":32}]}]}"#,
        )
        .unwrap();
        editor.rows[1].enabled = false;
        editor.rows[1].expanded = true;
        let rows = editor.rows.clone();
        let file = editor.file.clone();
        assert_ne!(rows[0].id, rows[1].id);
        editor.remove(1);
        editor.replace(Editor::import(r#"{"version":1,"steps":[{"op":"trim"}]}"#).unwrap());
        editor.clear();
        assert!(!editor.has_draft());
        editor.undo();
        assert_eq!(editor.rows[0].step.op(), "trim");
        editor.undo();
        assert_eq!(editor.file, file);
        assert_eq!(editor.undo(), Some(rows[1].id));
        assert!(editor.rows == rows);
        assert_eq!(editor.pipeline().steps.len(), 2);
        editor.clear();
        editor.undo();
        assert_eq!(editor.file, file);
        assert!(editor.rows == rows);
    }

    #[test]
    fn canvas_apply_targets_the_opening_row_and_preserves_undo_on_no_op() {
        let mut editor = Editor::import(
            r#"{"version":1,"steps":[{"op":"crop","rect":[1,2,3,4]},{"op":"trim"}]}"#,
        )
        .unwrap();
        let original = editor.rows[0].clone();
        editor.remove(1);
        assert!(!editor.apply_position(original.id, original.step.clone()));
        assert_eq!(editor.undo_label(), Some("Undo removal"));
        let replacement = Editor::import(r#"{"version":1,"steps":[{"op":"trim"}]}"#).unwrap();
        editor.replace(replacement);
        assert!(!editor.apply_position(original.id, original.step));
        assert_eq!(editor.rows[0].step.op(), "trim");
        editor.undo();
        let changed = Step::Crop(imgpipe::steps::Crop::new(
            [imgpipe::steps::Length::Px(2); 4],
        ));
        assert!(editor.apply_position(original.id, changed));
        assert_eq!(editor.undo_label(), None);
    }

    #[test]
    fn outputs_alone_are_a_draft() {
        let mut editor =
            Editor::import(r#"{"version":1,"outputs":[{"name":"image.png","format":"png"}]}"#)
                .unwrap();
        assert!(editor.has_draft());
        editor.replace(Editor::default());
        editor.undo();
        assert!(editor.has_outputs());
    }

    #[test]
    fn crop_dimensions_keep_invalid_drafts_out_of_the_pipeline() {
        let mut editor =
            Editor::import(r#"{"version":1,"steps":[{"op":"crop","rect":[0,0,20,"50%"]}]}"#)
                .unwrap();
        let rendered = editor.pipeline();
        for (field, percent, value) in [
            (0, false, ""),
            (0, false, "0"),
            (0, false, "1.5"),
            (1, true, "101"),
        ] {
            editor.rows[0].set_size(
                field,
                SizeInput {
                    value: value.into(),
                    percent,
                },
            );
            assert!(!editor.matches(&rendered));
            assert_eq!(editor.pipeline(), rendered);
        }
        editor.rows[0].set_size(0, SizeInput::pixels("20".into()));
        assert!(editor.invalid());
        editor.rows[0].set_size(
            1,
            SizeInput {
                value: "50".into(),
                percent: true,
            },
        );
        assert!(editor.matches(&rendered));
    }

    #[test]
    fn invalid_sizes_block_stale_results_until_corrected_or_disabled() {
        for (index, field) in ["width", "height", "max_long_side"].into_iter().enumerate() {
            let json =
                |value| format!(r#"{{"version":1,"steps":[{{"op":"resize","{field}":{value}}}]}}"#);
            assert!(Editor::import(&json(0)).is_err());
            let mut editor = Editor::import(&json(50)).unwrap();
            let rendered = editor.pipeline();
            for input in ["", "0", "-1", "1.5", "4294967296"] {
                editor.rows[0].set_size(index, SizeInput::pixels(input.into()));
                assert!(!editor.matches(&rendered));
                assert_eq!(editor.pipeline(), rendered);
            }
            editor.rows[0].enabled = false;
            assert!(editor.matches(&Pipeline::default()));
            editor.rows[0].enabled = true;
            editor.rows[0].set_size(index, SizeInput::pixels("1".into()));
            assert!(editor.matches(&Editor::import(&json(1)).unwrap().pipeline()));
        }
    }
}
