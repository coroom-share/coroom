use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::Track;

use super::{RemoteSession, not_running};
use crate::remote::SessionWarning;
use crate::remote::chat::ChatError;
use crate::remote::{Command, chat, guest, lock};
use crate::{Role, SessionError};

fn chat_ended() -> SessionError {
    SessionError::Chat(ChatError::Ended)
}

impl RemoteSession {
    pub fn set_video_paused(&self, paused: bool) -> Result<(), SessionError> {
        self.require_guest()?;
        let link = lock(&self.core.link);
        let held = {
            let mut held = lock(&self.core.held_codec);
            if self.core.video_paused.swap(paused, Ordering::AcqRel) == paused {
                return Ok(());
            }
            if paused { None } else { held.take() }
        };
        *lock(&self.core.video_resumed) = (!paused).then(Instant::now);
        tracing::info!(paused, "video {}", if paused { "off" } else { "on" });
        if !paused {
            if let Some(receiver) = &link.receiver {
                receiver.resync(Track::Video);
            }
            if let Some((codec, format)) = held
                && let Some(decode) = lock(&self.core.decode).clone()
                && decode.announces(codec, format)
            {
                let restart = decode.wanted() == Some((codec, format));
                guest::select_codec(&self.core, &decode, codec, format, restart);
            }
        }
        if let Some(control) = &link.control
            && let Err(err) = control.send(&ControlMessage::VideoPaused { paused })
        {
            tracing::warn!(
                error = %err,
                "could not tell the host about the video; the reconnection will repeat it"
            );
        }
        Ok(())
    }

    pub fn video_paused(&self) -> bool {
        self.core.video_paused.load(Ordering::Acquire)
    }

    pub fn reconnect(&self) -> Result<(), SessionError> {
        self.require_guest()?;
        self.send(Command::Reconnect)
    }

    pub fn send_chat(&self, text: &str) -> Result<(), SessionError> {
        let text = chat::validate_text(text).map_err(SessionError::Chat)?;
        if self.core.ended() {
            return Err(chat_ended());
        }
        let not_ready = || SessionError::Chat(ChatError::Opening);
        match self.core.role {
            Role::Host => {
                let commands = self.commands.as_ref().ok_or_else(not_ready)?;
                {
                    let mut chat = lock(&self.core.chat);
                    if chat.epoch().is_none() {
                        return Err(not_ready());
                    }
                    chat.own_rate(Instant::now(), true)
                        .map_err(SessionError::Chat)?;
                }
                commands.send(Command::Chat(text)).map_err(|_| chat_ended())
            }
            Role::Guest => {
                let control = lock(&self.core.link)
                    .control
                    .clone()
                    .ok_or(SessionError::Chat(ChatError::NoHost))?;
                let own_leaf = self
                    .core
                    .ring
                    .own_leaf()
                    .ok_or(SessionError::Chat(ChatError::NoKeys))?;
                let message = lock(&self.core.chat)
                    .seal_own(own_leaf, &text, Instant::now())
                    .map_err(SessionError::Chat)?;
                control
                    .send(&message)
                    .map_err(|err| SessionError::Chat(ChatError::Failed(err.to_string())))
            }
        }
    }

    pub fn reply_handoff(&self, code: Option<String>) -> Result<(), SessionError> {
        if self.core.role != Role::Guest {
            return Err(SessionError::Network("only a guest replies".into()));
        }
        let control = lock(&self.core.link)
            .control
            .clone()
            .ok_or_else(|| SessionError::Network("no connection to the host".into()))?;
        let runtime = self.runtime.as_ref().ok_or_else(not_running)?;
        let core = Arc::clone(&self.core);
        runtime.spawn(async move {
            if let Err(err) = control
                .send_wait(&ControlMessage::HandoffReply { code })
                .await
            {
                core.warn_with(SessionWarning::HandoffReplyFailed, err);
            }
        });
        Ok(())
    }
}
