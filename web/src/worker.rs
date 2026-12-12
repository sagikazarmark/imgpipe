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
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::JsCast;
use web_sys::{Blob, MessageChannel, MessageEvent, Worker, WorkerOptions, WorkerType};

pub struct Client {
    source: Blob,
    worker: RefCell<Option<Worker>>,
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
        if slot.is_none() {
            let options = WorkerOptions::new();
            options.set_type(WorkerType::Module);
            *slot = Some(Worker::new_with_options("/worker.js", &options).map_err(error)?);
        }
        Ok(Rc::new(Session {
            client: self.clone(),
            worker: slot.as_ref().unwrap().clone(),
        }))
    }

    fn reset(&self) {
        if let Some(worker) = self.worker.take() {
            worker.terminate();
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.reset();
    }
}

pub struct Session {
    client: Rc<Client>,
    worker: Worker,
}

impl Drop for Session {
    fn drop(&mut self) {
        let weak = Rc::downgrade(&self.client);
        self.client.idle.replace(Some(Timeout::new(60_000, move || {
            if let Some(client) = weak.upgrade() {
                client.reset();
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
        let preview = matches!(&request, Request::Render { format, .. } if format != "canvas");
        let channel = MessageChannel::new().map_err(error)?;
        let port = channel.port1();
        let (tx, mut rx) = mpsc::unbounded();
        let fail = tx.clone();
        let _failure = EventListener::new(&self.worker, "error", move |_| {
            let _ = fail.unbounded_send(Reply::Error(
                "Image worker failed. Try a smaller image or reload.".into(),
            ));
        });
        let _messages = EventListener::new(&port, "message", move |event| {
            let data = event.unchecked_ref::<MessageEvent>().data();
            let reply = serde_wasm_bindgen::from_value(data)
                .unwrap_or_else(|e| Reply::Error(e.to_string()));
            let _ = tx.unbounded_send(reply);
        });
        port.start();
        let message = serde_wasm_bindgen::to_value(&request).map_err(|e| e.to_string())?;
        self.worker
            .post_message_with_transfer(&message, &Array::of1(&channel.port2()))
            .map_err(error)?;
        while let Some(reply) = rx.next().await {
            if let Reply::Error(e) = reply {
                self.client.reset();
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
