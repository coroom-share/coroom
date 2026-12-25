use std::sync::Arc;
use std::time::{Duration, Instant};

use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::wl_data_offer::WlDataOffer;

use super::device::Shared;
use super::fetch;
use super::offer::Offer;
use crate::clip::DropEvent;

const SPACING: Duration = Duration::from_millis(150);

pub struct Drag {
    offer: Offer,
    serial: u32,
    kind: Option<String>,
    refused: bool,
    shown: bool,
    answered: Instant,
}

impl Drag {
    pub fn entered(offer: Offer, serial: u32) -> Self {
        let kind = fetch::wanted(&offer.kinds()).map(str::to_owned);
        let mut drag = Self {
            offer,
            serial,
            refused: kind.is_none(),
            kind,
            shown: false,
            answered: Instant::now(),
        };
        drag.answer();
        drag
    }

    fn answer(&mut self) {
        let action = match self.kind {
            Some(_) => DndAction::Copy,
            None => DndAction::empty(),
        };
        let kind = self.kind.as_deref().filter(|_| !self.refused);
        self.offer.answer(self.serial, kind, action);
        self.answered = Instant::now();
    }

    pub fn moved(&mut self) -> bool {
        if self.answered.elapsed() >= SPACING {
            self.answer();
        }
        !self.refused && !std::mem::replace(&mut self.shown, true)
    }

    pub fn judged(&mut self, offer: &WlDataOffer, refused: bool) {
        if self.offer.0 == *offer && self.refused != refused {
            self.refused = refused;
            self.answer();
        }
    }

    fn hidden(&self, shared: &Shared) {
        if self.shown {
            (shared.drops)(DropEvent::Left);
        }
    }

    pub fn left(self, shared: &Shared) {
        self.offer.0.destroy();
        self.hidden(shared);
    }

    pub fn dropped(self, shared: &Arc<Shared>) {
        self.hidden(shared);
        if self.refused {
            return self.offer.0.destroy();
        }
        let shared = Arc::clone(shared);
        super::aside(move || {
            let offered = fetch::dropped(&shared, &self.offer);
            shared.on_worker(move |_| self.finish());
            (shared.drops)(DropEvent::Dropped(offered));
        });
    }

    fn finish(mut self) {
        if self.offer.agreed() {
            self.answer();
            self.offer.0.finish();
        }
        self.offer.0.destroy();
    }
}
