use wayland_client::Proxy;
use wayland_client::protocol::wl_data_device::WlDataDevice;
use wayland_client::protocol::wl_keyboard::WlKeyboard;
use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::{Capability, WlSeat};
use wayland_client::protocol::wl_touch::WlTouch;

use super::device::Shared;
use super::drag::Drag;
use super::lock;
use super::offer::Offer;

const SEAT_VERSION: u32 = 5;

const RELEASE_SINCE: u32 = 3;

pub struct Seat {
    name: u32,
    seat: WlSeat,
    pub device: WlDataDevice,
    keyboard: Option<WlKeyboard>,
    pointer: Option<WlPointer>,
    touch: Option<WlTouch>,
    pub serial: u32,
    pub selection: Option<Offer>,
    pub drag: Option<Drag>,
}

impl Shared {
    pub fn add_seat(&self, registry: &WlRegistry, name: u32, version: u32) {
        let seat: WlSeat = registry.bind(name, version.min(SEAT_VERSION), &self.queue, name);
        let device = self.manager.get_data_device(&seat, &self.queue, name);
        lock(&self.seats).push(Seat {
            name,
            seat,
            device,
            keyboard: None,
            pointer: None,
            touch: None,
            serial: 0,
            selection: None,
            drag: None,
        });
    }

    pub fn remove_seat(&self, name: u32) {
        self.leave(name);
        lock(&self.seats).retain(|seat| seat.name != name);
    }

    pub fn with_seat<T>(&self, name: u32, change: impl FnOnce(&mut Seat) -> T) -> Option<T> {
        lock(&self.seats)
            .iter_mut()
            .find(|seat| seat.name == name)
            .map(change)
    }

    pub fn leave(&self, name: u32) {
        if let Some(drag) = self.with_seat(name, |seat| seat.drag.take()).flatten() {
            drag.left(self);
        }
    }

    pub fn used(&self, name: u32, serial: u32) {
        let mut seats = lock(&self.seats);
        if let Some(at) = seats.iter().position(|seat| seat.name == name) {
            seats[at].serial = serial;
            seats.swap(0, at);
        }
    }
}

impl Seat {
    pub fn set_inputs(&mut self, shared: &Shared, has: Capability) {
        let (seat, queue, name) = (&self.seat, &shared.queue, self.name);
        follow(
            &mut self.keyboard,
            has.contains(Capability::Keyboard),
            || seat.get_keyboard(queue, name),
            WlKeyboard::release,
        );
        follow(
            &mut self.pointer,
            has.contains(Capability::Pointer),
            || seat.get_pointer(queue, name),
            WlPointer::release,
        );
        follow(
            &mut self.touch,
            has.contains(Capability::Touch),
            || seat.get_touch(queue, name),
            WlTouch::release,
        );
    }
}

fn follow<P: Proxy>(input: &mut Option<P>, has: bool, get: impl FnOnce() -> P, release: fn(&P)) {
    if has {
        input.get_or_insert_with(get);
    } else if let Some(input) = input.take()
        && input.version() >= RELEASE_SINCE
    {
        release(&input);
    }
}
