use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_data_offer::WlDataOffer;
use wayland_client::protocol::wl_keyboard::{self, WlKeyboard};
use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, Capability, WlSeat};
use wayland_client::protocol::wl_touch::{self, WlTouch};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
};

use super::device::State;
use super::drag::Drag;
use super::offer::{Details, Offer};
use super::seat::Seat;
use crate::clip::DropEvent;

delegate_noop!(State: ignore WlDataDeviceManager);

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } if interface == WlSeat::interface().name => {
                state.shared.add_seat(registry, name, version);
            }
            wl_registry::Event::GlobalRemove { name } => state.shared.remove_seat(name),
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, u32> for State {
    fn event(
        state: &mut Self,
        _: &WlSeat,
        event: wl_seat::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities } = event {
            let shared = &state.shared;
            let has = Capability::from_bits_truncate(capabilities.into());
            shared.with_seat(*name, |seat| seat.set_inputs(shared, has));
        }
    }
}

impl Dispatch<WlKeyboard, u32> for State {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Enter { serial, .. }
        | wl_keyboard::Event::Key { serial, .. }
        | wl_keyboard::Event::Modifiers { serial, .. } = event
        {
            state.shared.used(*name, serial);
        }
    }
}

impl Dispatch<WlPointer, u32> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_pointer::Event::Button { serial, .. } = event {
            state.shared.used(*name, serial);
        }
    }
}

impl Dispatch<WlTouch, u32> for State {
    fn event(
        state: &mut Self,
        _: &WlTouch,
        event: wl_touch::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_touch::Event::Down { serial, .. } | wl_touch::Event::Up { serial, .. } = event {
            state.shared.used(*name, serial);
        }
    }
}

impl Dispatch<WlDataDevice, u32> for State {
    event_created_child!(State, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, Details::default()),
    ]);

    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let shared = &state.shared;
        match event {
            wl_data_device::Event::Selection { id } => {
                let old = shared.with_seat(*name, |seat| {
                    std::mem::replace(&mut seat.selection, id.map(Offer))
                });
                if let Some(old) = old.flatten() {
                    old.0.destroy();
                }
            }
            wl_data_device::Event::Enter { serial, id, .. } => {
                shared.leave(*name);
                let drag = id.map(|offer| Drag::entered(Offer(offer), serial));
                shared.with_seat(*name, |seat| seat.drag = drag);
            }
            wl_data_device::Event::Motion { .. } => {
                let shows = |seat: &mut Seat| seat.drag.as_mut().is_some_and(Drag::moved);
                if shared.with_seat(*name, shows) == Some(true) {
                    (shared.drops)(DropEvent::Entered);
                }
            }
            wl_data_device::Event::Leave => shared.leave(*name),
            wl_data_device::Event::Drop => {
                if let Some(drag) = shared.with_seat(*name, |seat| seat.drag.take()).flatten() {
                    drag.dropped(shared);
                }
            }
            _ => {}
        }
    }
}
