use std::time::Duration;

use tokio::sync::mpsc;

use super::{Parts, RemoteSession};
use crate::remote::SessionWarning;
use crate::remote::{Command, guest, host, input, lock};
use crate::{GuestId, Permissions, Role, Session, SessionError, SessionState};

impl Session for RemoteSession {
    fn role(&self) -> Role {
        self.core.role
    }

    fn state(&self) -> SessionState {
        self.core.state()
    }

    fn start(&mut self) -> Result<(), SessionError> {
        self.core.transition(SessionState::Connecting)?;
        let (Some(parts), Some(config)) = (self.parts.take(), self.config.take()) else {
            self.core.end(None);
            return Err(SessionError::Media("the session was already used".into()));
        };
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("coroom-net")
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(err) => {
                let err = SessionError::Network(format!("could not start the network task: {err}"));
                self.core.end(Some(err.clone()));
                return Err(err);
            }
        };
        let (commands, command_rx) = mpsc::unbounded_channel();
        let handle = runtime.handle();
        let started = match parts {
            Parts::Host {
                capturer,
                encoders,
                video,
                sink,
                audio,
            } => host::start(
                &self.core, config, capturer, encoders, video, sink, audio, handle, command_rx,
            ),
            Parts::Guest {
                decoders,
                sink,
                code,
                frames,
                audio,
            } => {
                *lock(&self.core.room_code) = Some(code.clone());
                guest::start(
                    &self.core, config, code, decoders, sink, frames, audio, handle, command_rx,
                )
            }
        };
        match started {
            Ok(started) => {
                self.main = Some(started.main);
                self.threads = started.threads;
                *lock(&self.core.commands) = Some(commands.clone());
                self.commands = Some(commands);
                self.runtime = Some(runtime);
                Ok(())
            }
            Err(err) => {
                self.core.end(Some(err.clone()));
                runtime.shutdown_timeout(Duration::from_millis(500));
                Err(err)
            }
        }
    }

    fn set_paused(&mut self, paused: bool) -> Result<(), SessionError> {
        self.require_host()?;
        self.core.transition(if paused {
            SessionState::Paused
        } else {
            SessionState::Active
        })?;
        if let Some(input) = lock(&self.core.host_input).as_ref() {
            input.job(input::Job::Paused(paused));
        }
        Ok(())
    }

    fn set_permissions(
        &mut self,
        guest: GuestId,
        permissions: Permissions,
    ) -> Result<(), SessionError> {
        self.require_host()?;
        let input_key = self.store_permissions(guest, permissions)?;
        if !input_key && (permissions.keyboard_mouse || permissions.gamepad_slot.is_some()) {
            tracing::info!(
                guest = guest.0,
                "no pairwise input key yet: their input is rejected until they set it up"
            );
        }
        if let Some(input) = lock(&self.core.host_input).as_ref() {
            input.job(input::Job::Permissions { guest, permissions });
        }
        if let Some(commands) = &self.commands {
            let _ = commands.send(Command::PermissionsChanged(guest));
        }
        Ok(())
    }

    fn kick(&mut self, guest: GuestId) -> Result<(), SessionError> {
        self.require_host()?;
        if !lock(&self.core.guests).contains_key(&guest) {
            return Err(SessionError::UnknownGuest(guest));
        }
        self.send(Command::Kick(guest))
    }

    fn close(&mut self) {
        if let Some(commands) = self.commands.take() {
            let _ = commands.send(Command::Close);
        }
        if let (Some(runtime), Some(main)) = (&self.runtime, self.main.take()) {
            let _ = runtime
                .block_on(async { tokio::time::timeout(Duration::from_secs(3), main).await });
        }
        self.join_threads();
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(Duration::from_secs(1));
        }
        self.parts = None;
        if self.summary.is_none() {
            self.summary = Some(self.live_summary());
        }
        self.core.end(None);
    }
}

impl Drop for RemoteSession {
    fn drop(&mut self) {
        if self.runtime.is_some() || !self.threads.is_empty() {
            self.close();
        }
    }
}

impl RemoteSession {
    fn join_threads(&mut self) {
        self.core.shared.finish(None);
        for (name, handle) in self.threads.drain(..) {
            if handle.join().is_err() {
                self.core.warn_with(
                    SessionWarning::Internal,
                    format_args!("thread `{name}` panicked"),
                );
            }
        }
    }

    fn store_permissions(
        &self,
        guest: GuestId,
        permissions: Permissions,
    ) -> Result<bool, SessionError> {
        let max = coroom_input::max_gamepads();
        let mut guests = lock(&self.core.guests);
        if !guests.contains_key(&guest) {
            return Err(SessionError::UnknownGuest(guest));
        }
        if let Some(slot) = permissions.gamepad_slot {
            if slot == 0 || slot > max {
                return Err(SessionError::InvalidPermissions(format!(
                    "gamepad slot {slot} does not exist (there are 1 to {max}; \
                     COROOM_MAX_GAMEPADS)"
                )));
            }
            if let Some(other) = guests.values().find(|status| {
                status.guest != guest && status.permissions.gamepad_slot == Some(slot)
            }) {
                return Err(SessionError::InvalidPermissions(format!(
                    "gamepad slot {slot} already belongs to guest {}",
                    other.guest.0
                )));
            }
        }
        let status = guests
            .get_mut(&guest)
            .ok_or(SessionError::UnknownGuest(guest))?;
        status.permissions = permissions;
        Ok(status.input_key)
    }
}
