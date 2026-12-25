use std::sync::Arc;
use std::time::Instant;

use coroom_codec::picture::Picture;
use coroom_transport::crypto::chat::seal_image;

use super::{RemoteSession, not_running};
use crate::remote::chat::image::{ChatImageId, ChatImageState, check_picture, wire_image};
use crate::remote::chat::{self, ChatError};
use crate::remote::guest::{Upload, upload_image};
use crate::remote::{Command, SessionEvent, lock};
use crate::{Role, SessionError};

fn failed(err: impl ToString) -> SessionError {
    SessionError::Chat(ChatError::Failed(err.to_string()))
}

impl RemoteSession {
    pub fn send_chat_image(
        &self,
        picture: &Picture,
        text: &str,
    ) -> Result<ChatImageId, SessionError> {
        let text = chat::validate_caption(text).map_err(SessionError::Chat)?;
        check_picture(picture).map_err(SessionError::Chat)?;
        if self.core.ended() {
            return Err(SessionError::Chat(ChatError::Ended));
        }
        match self.core.role {
            Role::Host => self.host_image(picture, text),
            Role::Guest => self.guest_image(picture, text),
        }
    }

    fn host_image(&self, picture: &Picture, text: String) -> Result<ChatImageId, SessionError> {
        let opening = || SessionError::Chat(ChatError::Opening);
        let commands = self.commands.as_ref().ok_or_else(opening)?;
        {
            let now = Instant::now();
            let mut chat = lock(&self.core.chat);
            if chat.epoch().is_none() {
                return Err(opening());
            }
            chat.can_send(now).map_err(SessionError::Chat)?;
            chat.own_image_rate(now, picture.bytes.len())
                .map_err(SessionError::Chat)?;
            chat.own_rate(now, true).map_err(SessionError::Chat)?;
        }
        let sealed = seal_image(&picture.bytes).map_err(failed)?;
        let id = sealed.id;
        let command = Command::ChatImage {
            text,
            image: wire_image(picture, id, *sealed.key),
            sealed: Arc::new(sealed.sealed),
        };
        commands
            .send(command)
            .map_err(|_| SessionError::Chat(ChatError::Ended))?;
        Ok(ChatImageId(id))
    }

    fn guest_image(&self, picture: &Picture, text: String) -> Result<ChatImageId, SessionError> {
        let runtime = self.runtime.as_ref().ok_or_else(not_running)?;
        let (connection, control, pacer) = {
            let link = lock(&self.core.link);
            match (&link.connection, &link.control, &link.bulk) {
                (Some(connection), Some(control), Some(pacer)) => {
                    (connection.clone(), control.clone(), Arc::clone(pacer))
                }
                _ => return Err(SessionError::Chat(ChatError::NoHost)),
            }
        };
        let own_leaf = self
            .core
            .ring
            .own_leaf()
            .ok_or(SessionError::Chat(ChatError::NoKeys))?;
        {
            let now = Instant::now();
            let mut chat = lock(&self.core.chat);
            chat.can_send(now).map_err(SessionError::Chat)?;
            chat.own_image_rate(now, picture.bytes.len())
                .map_err(SessionError::Chat)?;
        }
        let sealed = seal_image(&picture.bytes).map_err(failed)?;
        let id = sealed.id;
        let upload = Upload {
            connection,
            control,
            pacer,
            own_leaf,
            text,
            image: wire_image(picture, id, *sealed.key),
            sealed: sealed.sealed,
        };
        let state = lock(&self.core.images.shelf).sending(id, Arc::new(picture.bytes.clone()));
        let mut uploads = lock(&self.core.images.uploads);
        let turn = self.core.images.turns.take(id);
        let task = runtime.spawn(upload_image(Arc::clone(&self.core), upload, turn));
        uploads.insert(id, task.abort_handle());
        drop(uploads);
        self.core.emit(SessionEvent::ChatImage {
            id: ChatImageId(id),
            state,
        });
        Ok(ChatImageId(id))
    }

    pub fn cancel_chat_image(&self, id: ChatImageId) {
        if let Some(task) = lock(&self.core.images.uploads).remove(&id.0) {
            task.abort();
        }
        lock(&self.core.images.shelf).drop_outgoing(id.0, false);
    }

    pub fn fetch_chat_image(&self, id: ChatImageId) {
        if self.core.role == Role::Guest && lock(&self.core.images.shelf).request(id.0) {
            self.core.images.wake.notify_one();
        }
    }

    pub fn chat_image(&self, id: ChatImageId) -> Option<Arc<Vec<u8>>> {
        match self.core.role {
            Role::Host => lock(&self.core.images.vault).open(&id.0).map(Arc::new),
            Role::Guest => lock(&self.core.images.shelf).get(&id.0),
        }
    }

    pub fn chat_image_state(&self, id: ChatImageId) -> Option<ChatImageState> {
        match self.core.role {
            Role::Host => {
                if lock(&self.core.images.vault).has(&id.0) {
                    return Some(ChatImageState::Ready);
                }
                lock(&self.core.chat)
                    .image(&id.0)
                    .map(|_| ChatImageState::Gone)
            }
            Role::Guest => lock(&self.core.images.shelf).state(&id.0),
        }
    }
}
