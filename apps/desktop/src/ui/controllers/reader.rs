use std::sync::Arc;

use coroom_session::input::gamepad::{GamepadCapture, NoLink, PadChoice};
use tracing::warn;

use super::Snapshot;

#[derive(Default)]
pub struct Reader {
    local: Option<GamepadCapture>,
    local_failed: bool,
    last: Option<Snapshot>,
}

pub struct Room<'a> {
    pub capture: Option<&'a GamepadCapture>,
    pub failed: bool,
}

impl Reader {
    pub fn sync(
        &mut self,
        room: Option<Room<'_>>,
        wanted: bool,
        choice: &PadChoice,
    ) -> Option<Option<Snapshot>> {
        if room.is_some() || !wanted {
            self.local = None;
            self.local_failed = false;
        } else if self.local.is_none() && !self.local_failed {
            match GamepadCapture::spawn(Arc::new(NoLink), choice.clone()) {
                Ok(capture) => self.local = Some(capture),
                Err(err) => {
                    warn!(error = %err, "could not read the controllers outside a room");
                    self.local_failed = true;
                }
            }
        }
        let failed = room.as_ref().map_or(self.local_failed, |room| room.failed);
        let capture = room.and_then(|room| room.capture).or(self.local.as_ref());
        let now = match capture {
            Some(capture) => Some(Snapshot {
                seen: capture.seen(),
                unreadable: capture.error().is_some(),
            }),
            None if failed => Some(Snapshot {
                seen: Vec::new(),
                unreadable: true,
            }),
            None => None,
        };
        (now != self.last).then(|| {
            self.last.clone_from(&now);
            now
        })
    }

    pub fn rescan(&self, room: Option<&GamepadCapture>) {
        if let Some(capture) = room.or(self.local.as_ref()) {
            capture.rescan();
        }
    }
}
