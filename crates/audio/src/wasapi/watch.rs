use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use wasapi::{DeviceEnumerator, DeviceEventCallbacks, DeviceEventRegistration, Direction, Role};

use crate::follow::{self, DeviceEvent, Flow, Follower};

pub(super) struct Watch {
    _registration: DeviceEventRegistration,
    events: Receiver<DeviceEvent>,
    follower: Follower,
}

impl Watch {
    pub(super) fn start((flow, device): (Flow, Option<String>)) -> Option<Self> {
        let (sender, events) = channel();
        let mut callbacks = DeviceEventCallbacks::new();
        callbacks.set_default_device_callback(move |direction, role, device| {
            let _ = sender.send(DeviceEvent::DefaultChanged {
                flow: match direction {
                    Direction::Render => Flow::Output,
                    Direction::Capture => Flow::Input,
                },
                role: match role {
                    Role::Console => follow::Role::Console,
                    Role::Multimedia => follow::Role::Multimedia,
                    Role::Communications => follow::Role::Communications,
                },
                device,
            });
        });
        match DeviceEnumerator::new()
            .and_then(|enumerator| enumerator.register_notification_callback(callbacks))
        {
            Ok(registration) => Some(Self {
                _registration: registration,
                events,
                follower: Follower::new(flow, device),
            }),
            Err(err) => {
                tracing::warn!(%err, ?flow, "changes of the default device are not followed");
                None
            }
        }
    }

    pub(super) fn lost(&mut self) {
        self.follower
            .note(&DeviceEvent::Invalidated, Instant::now());
    }

    pub(super) fn due(&mut self) -> bool {
        let now = Instant::now();
        for event in self.events.try_iter() {
            self.follower.note(&event, now);
        }
        self.follower.due(now)
    }

    pub(super) fn opened(&mut self, device: Option<String>) {
        self.follower.opened(device);
    }
}
