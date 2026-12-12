use imgpipe::{Format, FrameInfo, Frames, Pipeline, Step};
use std::{collections::VecDeque, rc::Rc};

/// Entries share the pipeline description. Only steps up to `count` are part
/// of the key; zero is the decoded original. One cache belongs to one source.
pub(super) struct Checkpoint {
    pipeline: Rc<Pipeline>,
    pub input: FrameInfo,
    pub count: usize,
    pub frames: Rc<Frames>,
    encoded: Option<(Format, Vec<u8>)>,
}

impl Checkpoint {
    fn bytes(&self) -> u64 {
        self.frames.info().bytes() + self.encoded.as_ref().map_or(0, |(_, b)| b.len() as u64)
    }
}

pub(super) struct Cache {
    limit: u64,
    // Most recently used first. Cap the number of keys as well as payload
    // bytes, so tiny crops cannot accumulate unbounded pipeline metadata.
    entries: VecDeque<Checkpoint>,
}

impl Cache {
    pub fn new(limit: u64) -> Self {
        Self {
            limit,
            entries: VecDeque::new(),
        }
    }

    pub fn longest(&mut self, steps: &[Step]) -> Option<&Checkpoint> {
        let (index, _) = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| steps.starts_with(&entry.pipeline.steps[..entry.count]))
            .max_by_key(|(_, entry)| entry.count)?;
        let hit = self.entries.remove(index)?;
        self.entries.push_front(hit);
        self.entries.front()
    }

    pub fn insert(
        &mut self,
        input: FrameInfo,
        pipeline: &Rc<Pipeline>,
        count: usize,
        frames: &Rc<Frames>,
    ) {
        if frames.info().bytes() > self.limit {
            return;
        }
        self.entries.push_front(Checkpoint {
            input,
            pipeline: pipeline.clone(),
            count,
            frames: frames.clone(),
            encoded: None,
        });
        self.trim();
    }

    fn trim(&mut self) {
        let mut bytes = 0;
        let keep = self
            .entries
            .iter()
            .take(32)
            .take_while(|entry| {
                bytes += entry.bytes();
                bytes <= self.limit
            })
            .count();
        self.entries.truncate(keep);
    }

    // The worker encodes the most recent render. An oversized result can still
    // be displayed and downloaded without displacing smaller checkpoints.
    pub fn encoded(&self, frames: &Rc<Frames>, format: Format) -> Option<&[u8]> {
        let entry = self.entries.front()?;
        let (saved, bytes) = entry.encoded.as_ref()?;
        (Rc::ptr_eq(frames, &entry.frames) && *saved == format).then_some(bytes)
    }

    pub fn remember_encoding(&mut self, frames: &Rc<Frames>, format: Format, bytes: &[u8]) {
        if let Some(entry) = self.entries.front_mut()
            && Rc::ptr_eq(frames, &entry.frames)
            && frames.info().bytes() + bytes.len() as u64 <= self.limit
        {
            entry.encoded = Some((format, bytes.to_vec()));
            self.trim();
        }
    }
}
