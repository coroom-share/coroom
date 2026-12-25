use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop};
use wayland_server::Display;
use wayland_server::protocol::wl_compositor::WlCompositor as Compositor;
use wayland_server::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager as Manager};
use wayland_server::protocol::wl_seat::WlSeat as Seat;

use super::super::device::{Device, Shared};
use super::super::{foreign, lock};
use super::fake::{Fake, Goods};
use crate::clip::DropEvent;

const PATIENCE: Duration = Duration::from_secs(30);

const TICK: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 2_000_000,
};

type Order = Box<dyn FnOnce(&mut Fake) + Send>;

pub struct Window;

delegate_noop!(Window: ignore WlCompositor);
delegate_noop!(Window: ignore WlSurface);

impl Dispatch<WlRegistry, GlobalListContents> for Window {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

pub struct Bench {
    pub device: Option<Device>,
    pub window: EventQueue<Window>,
    events: Receiver<DropEvent>,
    orders: Option<Sender<Order>>,
    compositor: Option<JoinHandle<()>>,
}

fn serve(socket: UnixStream, orders: Receiver<Order>) {
    let mut display = Display::<Fake>::new().expect("display");
    let mut handle = display.handle();
    handle.create_global::<Fake, Compositor, ()>(4, ());
    handle.create_global::<Fake, Manager, ()>(3, ());
    let seat = handle.create_global::<Fake, Seat, ()>(5, ());
    let client = handle.insert_client(socket, Arc::new(())).expect("client");
    let mut fake = Fake {
        handle,
        client,
        seat: Some(seat),
        negotiates: true,
        verdict: Some(DndAction::Copy),
        serial: None,
        said: Vec::new(),
        silent: Vec::new(),
        device: None,
        keyboard: None,
        pointer: None,
        surface: None,
        sources: Vec::new(),
    };
    loop {
        let _ = poll(&mut [PollFd::new(&display, PollFlags::IN)], Some(&TICK));
        display.dispatch_clients(&mut fake).expect("requests");
        match orders.try_recv() {
            Ok(order) => order(&mut fake),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return,
        }
        let _ = display.flush_clients();
    }
}

impl Bench {
    pub fn start() -> Self {
        let (ours, theirs) = UnixStream::pair().expect("sockets");
        let (orders, taken) = channel();
        let compositor = std::thread::spawn(move || serve(ours, taken));
        let connection = Connection::from_socket(theirs).expect("connection");
        std::mem::forget(connection.clone());
        let (globals, mut window) = registry_queue_init::<Window>(&connection).expect("globals");
        let surfaces: WlCompositor = globals.bind(&window.handle(), 1..=4, ()).expect("bind");
        surfaces.create_surface(&window.handle(), ());
        window.roundtrip(&mut Window).expect("surface");
        let (sender, events) = channel();
        let drops = Arc::new(move |event| drop(sender.send(event)));
        let own = foreign(connection.backend().display_ptr().cast());
        let device = Device::start(own, None, drops).expect("device");
        let bench = Self {
            device: Some(device),
            window,
            events,
            orders: Some(orders),
            compositor: Some(compositor),
        };
        bench.until(|fake| fake.device.is_some() && fake.pointer.is_some());
        bench
    }

    pub fn shared(&self) -> Arc<Shared> {
        Arc::clone(&self.device.as_ref().expect("device").shared)
    }

    pub fn order(&self, order: impl FnOnce(&mut Fake) + Send + 'static) {
        let orders = self.orders.as_ref().expect("compositor");
        orders.send(Box::new(order)).expect("compositor");
    }

    pub fn ask<T: Send + 'static>(&self, order: impl FnOnce(&mut Fake) -> T + Send + 'static) -> T {
        let (done, answer) = channel();
        self.order(move |fake| drop(done.send(order(fake))));
        answer.recv_timeout(PATIENCE).expect("answer")
    }

    pub fn until(&self, ready: fn(&Fake) -> bool) {
        wait(|| self.ask(move |fake| ready(fake)));
    }

    pub fn said(&self) -> Vec<String> {
        self.ask(|fake| std::mem::take(&mut fake.said))
    }

    pub fn select(&self, goods: Goods) {
        let shared = self.shared();
        let current = || {
            let seats = lock(&shared.seats);
            let offer = seats.first()?.selection.as_ref()?;
            Some(offer.0.id())
        };
        let old = current();
        self.ask(move |fake| fake.select(goods));
        wait(|| current() != old);
    }

    pub fn event(&self) -> DropEvent {
        self.events.recv_timeout(PATIENCE).expect("event")
    }

    pub fn quiet(&self) -> bool {
        self.events.try_recv().is_err()
    }

    pub fn occupy_worker(&self) -> Sender<()> {
        let (release, held) = channel();
        let (started, busy) = channel();
        self.shared().on_worker(move |_| {
            started.send(()).expect("started");
            let _ = held.recv();
        });
        busy.recv_timeout(PATIENCE).expect("busy");
        release
    }

    pub fn hang_up(&mut self) {
        self.orders = None;
        let compositor = self.compositor.take().expect("compositor");
        compositor.join().expect("hung up");
    }
}

pub fn wait(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !ready() {
        assert!(Instant::now() < deadline, "it never happened");
        std::thread::yield_now();
    }
}
