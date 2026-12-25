use std::mem::ManuallyDrop;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use coroom_transport::proto::control::CHAT_TEXT_MAX_BYTES;
use rustix::event::{EventfdFlags, eventfd};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Proxy, QueueHandle};
use winit::event_loop::OwnedDisplayHandle;

use super::kinds::{TEXTS, among};
use super::offer::Offer;
use super::seat::Seat;
use super::worker::{self, Job};
use super::{Listener, Offered, fetch, lock};

pub const TEXT: usize = 2 * CHAT_TEXT_MAX_BYTES;

const READING: Duration = Duration::from_secs(1);

pub struct State {
    pub shared: Arc<Shared>,
}

pub struct Shared {
    pub seats: Mutex<Vec<Seat>>,
    pub jobs: Mutex<Vec<Job>>,
    pub wake: OwnedFd,
    pub stopped: AtomicBool,
    pub manager: WlDataDeviceManager,
    pub queue: QueueHandle<State>,
    pub drops: Listener,
    pub text: Mutex<Arc<str>>,
    connection: ManuallyDrop<Connection>,
    _display: Option<OwnedDisplayHandle>,
}

pub struct Device {
    pub shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Device {
    pub fn start(
        connection: Connection,
        display: Option<OwnedDisplayHandle>,
        drops: Listener,
    ) -> Result<Self, String> {
        let (globals, queue) =
            registry_queue_init::<State>(&connection).map_err(|err| err.to_string())?;
        let manager = globals
            .bind(&queue.handle(), 1..=3, ())
            .map_err(|err| err.to_string())?;
        let shared = Arc::new(Shared {
            seats: Mutex::default(),
            jobs: Mutex::default(),
            wake: eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)
                .map_err(|err| err.to_string())?,
            stopped: AtomicBool::new(false),
            manager,
            queue: queue.handle(),
            drops,
            text: Mutex::new(Arc::from("")),
            connection: ManuallyDrop::new(connection),
            _display: display,
        });
        for global in globals.contents().clone_list() {
            if global.interface == WlSeat::interface().name {
                shared.add_seat(globals.registry(), global.name, global.version);
            }
        }
        let state = State {
            shared: Arc::clone(&shared),
        };
        let worker = worker::spawn(queue, state).map_err(|err| err.to_string())?;
        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Release);
        self.shared.nudge();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Shared {
    pub fn pictures(&self) -> Vec<Offered> {
        self.selection()
            .map(|offer| fetch::pasted(self, &offer))
            .unwrap_or_default()
    }

    pub fn read_text(&self) -> Option<String> {
        let offer = self.selection()?;
        let kinds = offer.kinds();
        let kind = among(&TEXTS, &kinds).next()?;
        let bytes = offer.read(self, kind, TEXT, Instant::now() + READING)?;
        let text = String::from_utf8_lossy(&bytes[..bytes.len().min(TEXT)]);
        Some(text.replace("\r\n", "\n").replace('\r', "\n"))
    }

    pub fn write_text(&self, text: String) {
        *lock(&self.text) = text.into();
        self.on_worker(|shared| {
            let seats = lock(&shared.seats);
            let Some(seat) = seats.first() else {
                return;
            };
            let source = shared.manager.create_data_source(&shared.queue, ());
            for kind in TEXTS {
                source.offer(kind.to_owned());
            }
            seat.device.set_selection(Some(&source), seat.serial);
        });
    }

    fn selection(&self) -> Option<Offer> {
        lock(&self.seats).first()?.selection.clone()
    }

    pub fn flush(&self) -> Result<(), String> {
        if worker::busy(self.connection.flush())? {
            self.nudge();
        }
        Ok(())
    }
}
