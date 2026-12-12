//! One warm worker per open image. A render or position dialog holds a session;
//! dropping the last session starts the idle timeout, dropping the source terminates it.
use crate::{
    browser::error,
    protocol::{Reply, Request},
};
use futures_channel::mpsc;
use futures_util::StreamExt;
use gloo_events::EventListener;
use gloo_timers::callback::Timeout;
use imgpipe::Pipeline;
use js_sys::Array;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use wasm_bindgen::JsCast;
use web_sys::{Blob, MessageChannel, MessageEvent, Worker, WorkerOptions, WorkerType};

const WORKER_FAILED: &str = "Image worker failed. Try a smaller image or reload.";

// Old sessions can outlive a failed worker. Keep their accounting separate
// from any replacement created for the same source.
struct Running {
    worker: Worker,
    sessions: Cell<usize>,
    failed: Rc<Cell<bool>>,
    _failure: EventListener,
}

impl Running {
    fn start() -> Result<Self, String> {
        let options = WorkerOptions::new();
        options.set_type(WorkerType::Module);
        let worker = Worker::new_with_options("/worker.js", &options).map_err(error)?;
        let failed = Rc::new(Cell::new(false));
        let flag = failed.clone();
        let handle = worker.clone();
        let failure = EventListener::new(&worker, "error", move |_| {
            flag.set(true);
            handle.terminate();
        });
        Ok(Self {
            worker,
            sessions: Cell::new(0),
            failed,
            _failure: failure,
        })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if !self.failed.get() {
            self.worker.terminate();
        }
    }
}

pub struct Client {
    source: Blob,
    worker: RefCell<Option<Rc<Running>>>,
    idle: RefCell<Option<Timeout>>,
}

impl Client {
    pub fn new(source: Blob) -> Rc<Self> {
        Rc::new(Self {
            source,
            worker: RefCell::default(),
            idle: RefCell::default(),
        })
    }

    pub fn session(self: &Rc<Self>) -> Result<Rc<Session>, String> {
        self.idle.take();
        let mut slot = self.worker.borrow_mut();
        if slot.as_ref().is_none_or(|running| running.failed.get()) {
            *slot = Some(Rc::new(Running::start()?));
        }
        let running = slot.as_ref().unwrap().clone();
        running.sessions.set(running.sessions.get() + 1);
        Ok(Rc::new(Session {
            client: self.clone(),
            running,
        }))
    }
}

pub struct Session {
    client: Rc<Client>,
    running: Rc<Running>,
}

impl Drop for Session {
    fn drop(&mut self) {
        let remaining = self.running.sessions.get() - 1;
        self.running.sessions.set(remaining);
        if remaining != 0 || self.running.failed.get() {
            return;
        }
        let weak = Rc::downgrade(&self.client);
        self.client.idle.replace(Some(Timeout::new(60_000, move || {
            if let Some(client) = weak.upgrade() {
                client.worker.take();
            }
        })));
    }
}

impl Session {
    pub fn render(&self, pipeline: &Pipeline, format: &str) -> Request {
        Request::Render {
            source: self.client.source.clone(),
            pipeline: serde_json::to_string(pipeline).unwrap(),
            format: format.into(),
        }
    }

    /// Private reply ports isolate cancelled drafts and concurrent text layers.
    /// A lossless render can deliver pixels before its final encoded blob.
    pub async fn request(
        &self,
        request: Request,
        mut early: impl FnMut(Reply),
    ) -> Result<Reply, String> {
        if self.running.failed.get() {
            return Err(WORKER_FAILED.into());
        }
        let preview = matches!(&request, Request::Render { format, .. } if format != "canvas");
        let channel = MessageChannel::new().map_err(error)?;
        let port = channel.port1();
        let (tx, mut rx) = mpsc::unbounded();
        let fail = tx.clone();
        // Worker errors wake every outstanding request. An error on a private
        // port (e.g. invalid crop) only ends that request.
        let _failure = EventListener::new(&self.running.worker, "error", move |_| {
            let _ = fail.unbounded_send(Reply::Error(WORKER_FAILED.into()));
        });
        let _messages = EventListener::new(&port, "message", move |event| {
            let data = event.unchecked_ref::<MessageEvent>().data();
            let reply = serde_wasm_bindgen::from_value(data)
                .unwrap_or_else(|e| Reply::Error(e.to_string()));
            let _ = tx.unbounded_send(reply);
        });
        port.start();
        let message = serde_wasm_bindgen::to_value(&request).map_err(|e| e.to_string())?;
        self.running
            .worker
            .post_message_with_transfer(&message, &Array::of1(&channel.port2()))
            .map_err(error)?;
        while let Some(reply) = rx.next().await {
            if let Reply::Error(e) = reply {
                port.close();
                return Err(e);
            }
            if preview && matches!(reply, Reply::Pixels { .. }) {
                early(reply);
                continue;
            }
            port.close();
            return Ok(reply);
        }
        Err("Image worker disconnected".into())
    }
}
