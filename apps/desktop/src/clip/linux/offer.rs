use std::os::fd::AsFd;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::wl_data_offer::{Event, WlDataOffer};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};

use super::device::{Shared, State};
use super::{lock, pipe};

const ACTIONS_SINCE: u32 = 3;

const LONGEST_KIND: usize = 1024;

#[derive(Default)]
pub struct Details {
    pub kinds: Mutex<Vec<String>>,
    pub negotiable: AtomicBool,
    pub action: Mutex<Option<DndAction>>,
}

#[derive(Clone)]
pub struct Offer(pub WlDataOffer);

impl Offer {
    pub fn kinds(&self) -> Vec<String> {
        self.0
            .data::<Details>()
            .map(|details| lock(&details.kinds).clone())
            .unwrap_or_default()
    }

    pub fn read(
        &self,
        shared: &Shared,
        kind: &str,
        limit: usize,
        until: Instant,
    ) -> Option<Vec<u8>> {
        let ask = || {
            let (reader, writer) = std::io::pipe().map_err(|err| err.to_string())?;
            self.0.receive(kind.to_owned(), writer.as_fd());
            drop(writer);
            shared.flush()?;
            pipe::read(reader, limit, until).map_err(|err| err.to_string())
        };
        ask()
            .inspect_err(|err| tracing::info!(error = %err, "nothing read from another program"))
            .ok()
    }

    pub fn answer(&self, serial: u32, kind: Option<&str>, action: DndAction) {
        self.0.accept(serial, kind.map(str::to_owned));
        if self.0.version() >= ACTIONS_SINCE {
            self.0.set_actions(action, action);
        }
    }

    pub fn agreed(&self) -> bool {
        self.0.version() >= ACTIONS_SINCE
            && self
                .0
                .data::<Details>()
                .is_some_and(|details| match *lock(&details.action) {
                    Some(action) => action.intersects(DndAction::Copy | DndAction::Move),
                    None => !details.negotiable.load(Ordering::Relaxed),
                })
    }
}

impl Dispatch<WlDataOffer, Details> for State {
    fn event(
        state: &mut Self,
        offer: &WlDataOffer,
        event: Event,
        details: &Details,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            Event::Offer { mime_type } if mime_type.len() <= LONGEST_KIND => {
                lock(&details.kinds).push(mime_type);
            }
            Event::SourceActions { .. } => {
                details.negotiable.store(true, Ordering::Relaxed);
            }
            Event::Action { dnd_action } => {
                let action = DndAction::from_bits_truncate(dnd_action.into());
                *lock(&details.action) = Some(action);
                for seat in lock(&state.shared.seats).iter_mut() {
                    if let Some(drag) = &mut seat.drag {
                        drag.judged(offer, action.is_empty());
                    }
                }
            }
            _ => {}
        }
    }
}
