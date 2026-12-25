use std::sync::Arc;

use coroom_session::codec::picture::Picture;
use coroom_session::remote::{ChatImageId, ChatImageState};

use super::view::own_image;
use crate::events::{OutgoingImage, UiEvent};
use crate::sentence::{Failure, Sentence};

pub const TRAY_MAX: usize = 4;

type Sent = Result<ChatImageId, Failure>;

enum Stage {
    Tray,
    Sending,
    Failed(Sentence),
}

struct Item {
    key: u64,
    picture: Arc<Picture>,
    text: String,
    at_unix_ms: u64,
    ids: Vec<ChatImageId>,
    stage: Stage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taken {
    pub uploading: Option<ChatImageId>,
}

impl Item {
    fn uploading(&self) -> Option<ChatImageId> {
        match self.stage {
            Stage::Sending => self.ids.last().copied(),
            Stage::Tray | Stage::Failed(_) => None,
        }
    }

    fn shown_id(&self) -> String {
        self.ids
            .last()
            .map_or_else(|| self.key.to_string(), ChatImageId::to_string)
    }

    fn start(&mut self, now: u64, send: impl FnOnce(&Picture, &str) -> Sent) {
        self.at_unix_ms = now;
        self.stage = match send(&self.picture, &self.text) {
            Ok(id) => {
                self.ids.push(id);
                Stage::Sending
            }
            Err(failure) => {
                tracing::warn!(error = %failure, "a chat image was not sent");
                Stage::Failed(failure.sentence)
            }
        };
    }

    fn view(&self) -> OutgoingImage {
        let (state, error) = match &self.stage {
            Stage::Tray => ("tray", None),
            Stage::Sending => ("sending", None),
            Stage::Failed(why) => ("failed", Some(why.clone())),
        };
        OutgoingImage {
            key: self.key,
            text: self.text.clone(),
            at_unix_ms: self.at_unix_ms,
            image: own_image(self.shown_id(), &self.picture, state),
            error,
        }
    }
}

#[derive(Default)]
pub struct Outbox {
    items: Vec<Item>,
    dropped: Vec<u64>,
}

impl Outbox {
    pub fn tray(&self) -> usize {
        self.items
            .iter()
            .filter(|item| matches!(item.stage, Stage::Tray))
            .count()
    }

    pub fn add(&mut self, key: u64, picture: Picture) -> Result<(), Failure> {
        if self.dropped.contains(&key) {
            return Ok(());
        }
        if self.tray() >= TRAY_MAX {
            let full = Sentence::new("image_tray_full");
            return Err(Failure::new(full, "the tray is full"));
        }
        let item = Item {
            key,
            picture: Arc::new(picture),
            text: String::new(),
            at_unix_ms: 0,
            ids: Vec::new(),
            stage: Stage::Tray,
        };
        let at = self.items.partition_point(|before| before.key < key);
        self.items.insert(at, item);
        Ok(())
    }

    pub fn send(&mut self, text: &str, now: u64, mut send: impl FnMut(&Picture, &str) -> Sent) {
        let mut text = text;
        for item in &mut self.items {
            if matches!(item.stage, Stage::Tray) {
                item.text = std::mem::take(&mut text).to_owned();
                item.start(now, &mut send);
            }
        }
    }

    pub fn retry(&mut self, key: u64, now: u64, send: impl FnOnce(&Picture, &str) -> Sent) {
        let failed = |item: &&mut Item| item.key == key && matches!(item.stage, Stage::Failed(_));
        if let Some(item) = self.items.iter_mut().find(failed) {
            item.start(now, send);
        }
    }

    pub fn failed(&mut self, id: ChatImageId, state: ChatImageState) -> bool {
        if !matches!(state, ChatImageState::Failed(_)) {
            return false;
        }
        let own = |item: &&mut Item| item.uploading() == Some(id);
        let Some(item) = self.items.iter_mut().find(own) else {
            return false;
        };
        item.stage = Stage::Failed(Sentence::new("image_not_sent"));
        true
    }

    fn take(&mut self, which: impl Fn(&Item) -> bool) -> Option<Item> {
        let at = self.items.iter().position(which)?;
        Some(self.items.remove(at))
    }

    pub fn remove(&mut self, key: u64) -> Option<Taken> {
        let Some(item) = self.take(|item| item.key == key) else {
            self.dropped.push(key);
            return None;
        };
        Some(Taken {
            uploading: item.uploading(),
        })
    }

    pub fn arrived(&mut self, id: ChatImageId) -> Option<Taken> {
        let item = self.take(|item| item.ids.contains(&id))?;
        Some(Taken {
            uploading: item.uploading().filter(|&uploading| uploading != id),
        })
    }

    pub fn picture(&self, shown_id: &str) -> Option<Arc<Picture>> {
        self.items
            .iter()
            .find(|item| item.shown_id() == shown_id)
            .map(|item| Arc::clone(&item.picture))
    }

    pub fn event(&self) -> UiEvent {
        UiEvent::ChatOutbox {
            images: self.items.iter().map(Item::view).collect(),
        }
    }
}
