use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use quinn::congestion::{BbrConfig, Controller, ControllerFactory, CubicConfig};
use quinn_proto::RttEstimator;

use super::window::{MIN_WINDOW, controller_window};

#[derive(Debug)]
pub struct CongestionShared {
    target_kbps: AtomicU32,
    ecn_events: AtomicU64,
    loss_events: AtomicU64,
    window: AtomicU64,
}

impl CongestionShared {
    pub fn new(target_kbps: u32) -> Arc<Self> {
        Arc::new(Self {
            target_kbps: AtomicU32::new(target_kbps),
            ecn_events: AtomicU64::new(0),
            loss_events: AtomicU64::new(0),
            window: AtomicU64::new(MIN_WINDOW),
        })
    }

    pub fn set_target_kbps(&self, kbps: u32) {
        self.target_kbps.store(kbps, Ordering::Relaxed);
    }

    pub fn target_kbps(&self) -> u32 {
        self.target_kbps.load(Ordering::Relaxed)
    }

    pub fn ecn_events(&self) -> u64 {
        self.ecn_events.load(Ordering::Relaxed)
    }

    pub fn loss_events(&self) -> u64 {
        self.loss_events.load(Ordering::Relaxed)
    }

    pub fn window(&self) -> u64 {
        self.window.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone)]
pub struct MediaController {
    shared: Arc<CongestionShared>,
    rtt: Duration,
}

impl MediaController {
    pub fn shared(&self) -> &Arc<CongestionShared> {
        &self.shared
    }
}

impl Controller for MediaController {
    fn on_ack(
        &mut self,
        _now: Instant,
        _sent: Instant,
        _bytes: u64,
        _app_limited: bool,
        rtt: &RttEstimator,
    ) {
        self.rtt = rtt.get();
    }

    fn on_congestion_event(
        &mut self,
        _now: Instant,
        _sent: Instant,
        _is_persistent_congestion: bool,
        lost_bytes: u64,
    ) {
        let counter = if lost_bytes == 0 {
            &self.shared.ecn_events
        } else {
            &self.shared.loss_events
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }

    fn on_mtu_update(&mut self, _new_mtu: u16) {}

    fn window(&self) -> u64 {
        let window = controller_window(self.shared.target_kbps(), self.rtt);
        self.shared.window.store(window, Ordering::Relaxed);
        window
    }

    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(self.clone())
    }

    fn initial_window(&self) -> u64 {
        controller_window(self.shared.target_kbps(), self.rtt)
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

#[derive(Debug)]
pub struct MediaControllerFactory {
    shared: Arc<CongestionShared>,
}

impl MediaControllerFactory {
    pub fn new(shared: Arc<CongestionShared>) -> Arc<Self> {
        Arc::new(Self { shared })
    }
}

impl ControllerFactory for MediaControllerFactory {
    fn build(self: Arc<Self>, _now: Instant, _current_mtu: u16) -> Box<dyn Controller> {
        Box::new(MediaController {
            shared: Arc::clone(&self.shared),
            rtt: Duration::from_millis(333),
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Congestion {
    #[default]
    Media,
    Bbr,
    Standard,
}

impl Congestion {
    pub(crate) fn factory(
        self,
        shared: &Arc<CongestionShared>,
    ) -> Arc<dyn ControllerFactory + Send + Sync> {
        match self {
            Congestion::Media => MediaControllerFactory::new(Arc::clone(shared)),
            Congestion::Bbr => Arc::new(BbrConfig::default()),
            Congestion::Standard => Arc::new(CubicConfig::default()),
        }
    }
}
