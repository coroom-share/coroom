use std::time::{SystemTime, UNIX_EPOCH};

use coroom_session::codec::picture::Picture;
use coroom_session::remote::chat::validate_caption;
use coroom_session::remote::{ChatImageId, ChatLine};

use super::*;
use crate::events::Chat;
use crate::images::{self, Outbox, Taken};

fn unix_ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn ended() -> Failure {
    Failure::new(Sentence::new("chat_error_ended"), "no longer in the room")
}

impl Guest {
    pub(super) fn show_outbox(&self) {
        self.changed(&lock(&self.outbox));
    }

    fn changed(&self, outbox: &Outbox) {
        if !self.over() {
            (self.emit)(outbox.event());
        }
    }

    fn over(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    pub(super) fn close_outbox(&self) {
        let _quiet = lock(&self.outbox);
        self.stop.store(true, Ordering::Release);
    }

    fn upload(&self, picture: &Picture, text: &str) -> Result<ChatImageId, Failure> {
        lock(&self.session)
            .as_ref()
            .ok_or_else(ended)?
            .send_chat_image(picture, text)
            .map_err(Failure::from)
    }

    pub fn add_image(&self, key: u64, picture: Picture) -> Result<(), Failure> {
        let mut outbox = lock(&self.outbox);
        if self.over() {
            return Err(ended());
        }
        outbox.add(key, picture)?;
        self.changed(&outbox);
        Ok(())
    }

    pub fn send_chat(&self, text: &str) -> Result<(), Failure> {
        let mut outbox = lock(&self.outbox);
        let text = text.trim();
        if outbox.tray() == 0 {
            if text.is_empty() {
                return Ok(());
            }
            return lock(&self.session)
                .as_ref()
                .ok_or_else(ended)?
                .send_chat(text)
                .map_err(Failure::from);
        }
        validate_caption(text)?;
        outbox.send(text, unix_ms_now(), |picture, text| {
            self.upload(picture, text)
        });
        self.changed(&outbox);
        Ok(())
    }

    pub fn retry_image(&self, key: u64) {
        let mut outbox = lock(&self.outbox);
        outbox.retry(key, unix_ms_now(), |picture, text| {
            self.upload(picture, text)
        });
        self.changed(&outbox);
    }

    pub fn remove_image(&self, key: u64) {
        let mut outbox = lock(&self.outbox);
        if let Some(taken) = outbox.remove(key) {
            self.changed(&outbox);
            self.cancel(taken);
        }
    }

    fn cancel(&self, taken: Taken) {
        if let (Some(id), Some(session)) = (taken.uploading, lock(&self.session).as_ref()) {
            session.cancel_chat_image(id);
        }
    }

    pub fn fetch_image(&self, id: &str) {
        if let (Ok(id), Some(session)) = (id.parse(), lock(&self.session).as_ref()) {
            session.fetch_chat_image(id);
        }
    }

    pub fn image_bytes(&self, id: &str) -> Option<Arc<Vec<u8>>> {
        if let Some(picture) = lock(&self.outbox).picture(id) {
            return Some(Arc::new(picture.bytes.clone()));
        }
        lock(&self.session).as_ref()?.chat_image(id.parse().ok()?)
    }

    fn chat(&self, line: &ChatLine) -> Chat {
        let mut chat = Chat::from(line);
        if let (Some(shown), Some(image)) = (&mut chat.image, &line.image)
            && let Some(session) = lock(&self.session).as_ref()
            && let Some(state) = session.chat_image_state(image.id)
        {
            shown.progress = images::progress(state);
        }
        chat
    }

    fn arrived(&self, lines: &[ChatLine]) {
        let mut outbox = lock(&self.outbox);
        let own = lines.iter().filter(|line| line.own);
        for image in own.filter_map(|line| line.image.as_ref()) {
            if let Some(taken) = outbox.arrived(image.id) {
                self.changed(&outbox);
                self.cancel(taken);
            }
        }
    }

    pub(super) fn forward_chat(&self, event: &SessionEvent, emit: &Emit) -> bool {
        match event {
            &SessionEvent::ChatImage { id, state } => {
                emit(UiEvent::ChatImage {
                    id: id.to_string(),
                    progress: images::progress(state),
                });
                let mut outbox = lock(&self.outbox);
                if outbox.failed(id, state) {
                    self.changed(&outbox);
                }
            }
            SessionEvent::ChatMessage(line) => {
                emit(UiEvent::Chat(self.chat(line)));
                self.arrived(std::slice::from_ref(line));
            }
            SessionEvent::ChatHistory { messages } => {
                emit(UiEvent::ChatHistory {
                    messages: messages.iter().map(|line| self.chat(line)).collect(),
                });
                self.arrived(messages);
            }
            _ => return false,
        }
        true
    }
}
