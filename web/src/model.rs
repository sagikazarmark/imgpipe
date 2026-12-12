use dioxus::html::FileData;
use dioxus::prelude::*;
use imgpipe::{Pipeline, Step, config::PipelineFile, steps::*};
use serde::Deserialize;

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
    pub fn sample() -> Self {
        let rows = vec![
            Row {
                expanded: false,
                ..Row::new(Step::Resize(Resize {
                    max_long_side: Some(1280),
                    ..Default::default()
                }))
            },
            Row::new(Step::Adjust(Adjust {
                brightness: 1.05,
                contrast: 1.1,
                saturation: 1.15,
                ..Default::default()
            })),
            Row {
                expanded: false,
                ..Row::new(Step::Sharpen(Sharpen {
                    amount: 0.3,
                    ..Default::default()
                }))
            },
        ];
        Self {
            rows,
            ..Default::default()
        }
    }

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

    pub fn export(&self) {
        let mut file = self.file.clone();
        file.pipeline = self.pipeline();
        let js = document::eval(
            r#"
            const link = document.createElement('a');
            link.href = URL.createObjectURL(new Blob([await dioxus.recv()], { type: 'application/json' }));
            link.download = 'pipeline.json';
            link.click();
            setTimeout(() => URL.revokeObjectURL(link.href), 1000);
        "#,
        );
        let _ = js.send(serde_json::to_string_pretty(&file).unwrap());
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

#[derive(Deserialize)]
pub struct Photo {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub size: u64,
}

impl Photo {
    pub fn details(&self) -> String {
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
    pub name: String,
    pub source: Photo,
    pub rendered: Option<(Pipeline, Photo)>,
    pub format: String,
    pub original: bool,
    pub busy: bool,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            name: "alpine-lake.jpg".into(),
            source: Photo {
                url: "/alpine-lake.jpg".into(),
                width: 1600,
                height: 1000,
                size: 464623,
            },
            rendered: None,
            format: "png".into(),
            original: false,
            busy: false,
        }
    }
}

async fn process(url: &str, pipeline: Option<&Pipeline>, format: &str) -> Result<Photo, String> {
    let js = document::eval(include_str!("render.js"));
    let json = pipeline.map(|p| serde_json::to_string(p).unwrap());
    js.send((url, json, format)).map_err(|e| e.to_string())?;
    js.join().await.map_err(|e| e.to_string())?
}

#[derive(Clone, Copy, PartialEq)]
pub struct Studio {
    pub editor: Signal<Editor>,
    pub preview: Signal<Preview>,
    pub error: Signal<Option<String>>,
}

impl Studio {
    pub fn render(mut self) {
        if self.preview.peek().busy {
            return;
        }
        self.error.set(None);
        let pipeline = self.editor.peek().pipeline();
        let url = self.preview.peek().source.url.clone();
        let format = self.preview.peek().format.clone();
        self.preview.write().busy = true;
        spawn(async move {
            let result = process(&url, Some(&pipeline), &format).await;
            let mut preview = self.preview.write();
            preview.busy = false;
            match result {
                Ok(photo) => {
                    preview.rendered = Some((pipeline, photo));
                    preview.original = false;
                }
                Err(e) => self.error.set(Some(e)),
            }
        });
    }

    pub fn upload(mut self, files: Vec<FileData>) {
        if self.preview.peek().busy {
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
        let name = file.name();
        let Ok(url) = web_sys::Url::create_object_url_with_blob(blob) else {
            return;
        };
        self.error.set(None);
        self.preview.write().busy = true;
        spawn(async move {
            let result = process(&url, None, "").await;
            let mut preview = self.preview.write();
            preview.busy = false;
            match result {
                Ok(photo) => {
                    preview.source = photo;
                    preview.name = name;
                    preview.rendered = None;
                    preview.original = true;
                }
                Err(e) => {
                    let _ = web_sys::Url::revoke_object_url(&url);
                    self.error.set(Some(e));
                }
            }
        });
    }
}
