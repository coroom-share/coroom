use std::sync::Arc;

use coroom_audio::apps::AppFilter;
use coroom_capture::Capturer;
use coroom_input::inject::EisProvider;
use coroom_transport::proto::signal::is_valid_room_code;
use crossbeam_channel as channel;

use super::{RemoteSession, not_running};
use crate::remote::{Command, HostControl, MoveWaiter, VideoChange, host};
use crate::{GuestId, SessionError};

impl RemoteSession {
    pub fn invite(&self, user: u64) -> Result<(), SessionError> {
        self.require_host()?;
        self.send(Command::Invite(user))
    }

    pub fn decline_join(&self, user: u64) -> Result<(), SessionError> {
        self.require_host()?;
        self.send(Command::DeclineJoin(user))
    }

    pub fn host_control(&self) -> Result<HostControl, SessionError> {
        self.require_host()?;
        let commands = self.commands.clone().ok_or_else(not_running)?;
        Ok(HostControl {
            core: Arc::clone(&self.core),
            commands,
        })
    }

    pub fn switch_capture(
        &self,
        capturer: Box<dyn Capturer>,
        eis: Option<EisProvider>,
    ) -> Result<(), SessionError> {
        self.host_control()?.switch_capture(capturer, eis)
    }

    pub fn set_app_audio(&self, filter: AppFilter) -> Result<(), SessionError> {
        self.host_control()?.set_app_audio(filter)
    }

    pub fn set_video(&self, change: VideoChange) -> Result<(), SessionError> {
        self.host_control()?.set_video(change)
    }

    pub fn offer_handoff(&self, guest: GuestId) -> Result<(), SessionError> {
        self.require_host()?;
        self.send(Command::OfferHandoff(guest))
    }

    pub fn cancel_handoff(&self, guest: GuestId) -> Result<(), SessionError> {
        self.require_host()?;
        self.send(Command::CancelHandoff(guest))
    }

    pub fn move_to_room(&self, code: &str, host_name: &str) -> Result<MoveWaiter, SessionError> {
        self.require_host()?;
        if !is_valid_room_code(code) {
            return Err(SessionError::Network(format!("invalid room code: {code}")));
        }
        let (done, waiter) = channel::bounded(1);
        self.send(Command::MoveToRoom {
            code: code.to_owned(),
            host_name: host::truncate_name(host_name),
            done,
        })?;
        Ok(MoveWaiter(waiter))
    }

    pub fn clear_chat(&self) -> Result<(), SessionError> {
        self.require_host()?;
        self.send(Command::ChatClear)
    }
}
