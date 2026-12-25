use std::io::Write;
use std::os::fd::OwnedFd;

use wayland_server::backend::GlobalId;
use wayland_server::protocol::wl_compositor::{self, WlCompositor};
use wayland_server::protocol::wl_data_device::{self, WlDataDevice};
use wayland_server::protocol::wl_data_device_manager::{self, DndAction, WlDataDeviceManager};
use wayland_server::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_server::protocol::wl_data_source::{self, WlDataSource};
use wayland_server::protocol::wl_keyboard::{self, WlKeyboard};
use wayland_server::protocol::wl_pointer::{self, WlPointer};
use wayland_server::protocol::wl_seat::{self, Capability, WlSeat};
use wayland_server::protocol::wl_surface::{self, WlSurface};
use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource, WEnum,
};

pub type Goods = Vec<(&'static str, Option<Vec<u8>>)>;

pub struct Fake {
    pub handle: DisplayHandle,
    pub client: Client,
    pub seat: Option<GlobalId>,
    pub negotiates: bool,
    pub verdict: Option<DndAction>,
    pub serial: Option<u32>,
    pub said: Vec<String>,
    pub silent: Vec<OwnedFd>,
    pub device: Option<WlDataDevice>,
    pub keyboard: Option<WlKeyboard>,
    pub pointer: Option<WlPointer>,
    pub surface: Option<WlSurface>,
    pub sources: Vec<WlDataSource>,
}

impl Fake {
    pub fn offer(&mut self, goods: Goods) -> WlDataOffer {
        let device = self.device().clone();
        let kinds: Vec<_> = goods.iter().map(|(kind, _)| *kind).collect();
        let offer = self
            .client
            .create_resource::<WlDataOffer, Goods, Self>(&self.handle, device.version(), goods)
            .expect("offer");
        device.data_offer(&offer);
        for kind in kinds {
            offer.offer(kind.to_owned());
        }
        offer
    }

    pub fn device(&self) -> &WlDataDevice {
        self.device.as_ref().expect("data device")
    }

    pub fn select(&mut self, goods: Goods) {
        let offer = self.offer(goods);
        self.device().selection(Some(&offer));
    }

    pub fn enter(&mut self, goods: Goods) {
        let offer = self.offer(goods);
        if self.negotiates {
            offer.source_actions(DndAction::Copy);
        }
        let surface = self.surface.as_ref().expect("surface");
        self.device().enter(7, surface, 1.0, 1.0, Some(&offer));
    }

    pub fn press(&self, serial: u32) {
        let pointer = self.pointer.as_ref().expect("pointer");
        pointer.button(serial, 0, 0x110, wl_pointer::ButtonState::Pressed);
    }

    pub fn hover(&mut self, goods: Goods) {
        self.enter(goods);
        self.device().motion(1, 2.0, 2.0);
    }
}

impl Dispatch<WlDataOffer, Goods> for Fake {
    fn request(
        fake: &mut Self,
        _: &Client,
        offer: &WlDataOffer,
        request: wl_data_offer::Request,
        goods: &Goods,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        fake.said.push(match request {
            wl_data_offer::Request::Accept { mime_type, .. } => {
                format!("accept {}", mime_type.as_deref().unwrap_or("nothing"))
            }
            wl_data_offer::Request::Receive { mime_type, fd } => {
                let reply = goods.iter().find(|(kind, _)| *kind == mime_type);
                match reply.and_then(|(_, bytes)| bytes.clone()) {
                    Some(bytes) => drop(std::thread::spawn(move || {
                        std::fs::File::from(fd).write_all(&bytes)
                    })),
                    None => fake.silent.push(fd),
                }
                format!("receive {mime_type}")
            }
            wl_data_offer::Request::SetActions { dnd_actions, .. } => {
                let copies = dnd_actions == WEnum::Value(DndAction::Copy);
                if let Some(action) = fake.verdict.filter(|_| copies) {
                    offer.action(action);
                }
                format!("copy {copies}")
            }
            wl_data_offer::Request::Finish => "finish".to_owned(),
            _ => "destroy".to_owned(),
        });
    }
}

impl Dispatch<WlDataDevice, ()> for Fake {
    fn request(
        fake: &mut Self,
        _: &Client,
        _: &WlDataDevice,
        request: wl_data_device::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let wl_data_device::Request::SetSelection { source, serial } = request {
            fake.said.push(format!("selection {serial}"));
            if fake.serial.replace(serial) == Some(serial) {
                return;
            }
            if let Some(old) = fake.sources.last() {
                old.cancelled();
            }
            fake.sources.extend(source);
        }
    }
}

macro_rules! global {
    ($interface:ident, $made:ident => $after:expr) => {
        impl GlobalDispatch<$interface, ()> for Fake {
            fn bind(
                _: &mut Self,
                _: &DisplayHandle,
                _: &Client,
                resource: New<$interface>,
                (): &(),
                init: &mut DataInit<'_, Self>,
            ) {
                let $made = init.init(resource, ());
                $after
            }
        }
    };
}

global!(WlCompositor, _made => ());
global!(WlDataDeviceManager, _made => ());
global!(WlSeat, seat => seat.capabilities(Capability::from_bits_retain(0x13)));

macro_rules! requests {
    ($interface:ident, $module:ident, $fake:ident, $init:ident, { $($request:pat => $then:expr,)* }) => {
        impl Dispatch<$interface, ()> for Fake {
            fn request(
                $fake: &mut Self,
                _: &Client,
                _: &$interface,
                request: $module::Request,
                (): &(),
                _: &DisplayHandle,
                $init: &mut DataInit<'_, Self>,
            ) {
                match request {
                    $($request => $then,)*
                    _ => {}
                }
            }
        }
    };
}

requests!(WlCompositor, wl_compositor, fake, init, {
    wl_compositor::Request::CreateSurface { id } => fake.surface = Some(init.init(id, ())),
});
requests!(WlDataDeviceManager, wl_data_device_manager, fake, init, {
    wl_data_device_manager::Request::GetDataDevice { id, .. } => fake.device = Some(init.init(id, ())),
    wl_data_device_manager::Request::CreateDataSource { id } => drop(init.init(id, ())),
});
requests!(WlSeat, wl_seat, fake, init, {
    wl_seat::Request::GetKeyboard { id } => fake.keyboard = Some(init.init(id, ())),
    wl_seat::Request::GetPointer { id } => fake.pointer = Some(init.init(id, ())),
});
requests!(WlDataSource, wl_data_source, fake, _init, {
    wl_data_source::Request::Offer { mime_type } => fake.said.push(format!("offer {mime_type}")),
    wl_data_source::Request::Destroy => fake.said.push("source destroyed".to_owned()),
});
requests!(WlKeyboard, wl_keyboard, _fake, _init, {});
requests!(WlPointer, wl_pointer, _fake, _init, {});
requests!(WlSurface, wl_surface, _fake, _init, {});
