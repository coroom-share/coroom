use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::task::JoinHandle;

mod link;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LossyConfig {
    pub loss: f64,
    pub delay: Duration,
    pub jitter: Duration,
    pub rate_bps: Option<u64>,
    pub queue_limit: Duration,
    pub seed: u64,
    pub outages: Option<Outages>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outages {
    pub period: Duration,
    pub length: Duration,
}

impl Outages {
    pub fn active(&self, elapsed: Duration) -> bool {
        let period = self.period.as_nanos().max(1);
        let phase = elapsed.as_nanos() % period;
        elapsed.as_nanos() >= period && phase < self.length.as_nanos()
    }
}

pub const PROFILES: [&str; 5] = ["lan", "good", "medium", "bad", "bottleneck"];

impl LossyConfig {
    pub fn profile(name: &str) -> Option<Self> {
        let base = Self::contract();
        let ms = Duration::from_millis;
        Some(match name {
            "lan" => Self {
                loss: 0.0,
                delay: ms(1),
                jitter: Duration::ZERO,
                ..base
            },
            "good" => Self {
                loss: 0.005,
                delay: ms(15),
                jitter: ms(3),
                ..base
            },
            "medium" => Self {
                loss: 0.02,
                delay: ms(30),
                jitter: ms(10),
                ..base
            },
            "bad" => Self {
                loss: 0.05,
                delay: ms(60),
                jitter: ms(20),
                ..base
            },
            "bottleneck" => Self {
                loss: 0.0,
                delay: ms(10),
                jitter: Duration::ZERO,
                rate_bps: Some(8_000_000),
                ..base
            },
            _ => return None,
        })
    }

    pub fn contract() -> Self {
        Self {
            loss: 0.02,
            delay: Duration::from_millis(10),
            jitter: Duration::from_millis(5),
            rate_bps: None,
            queue_limit: Duration::from_millis(200),
            seed: 0x5EED_C0DE,
            outages: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct LossyStats {
    forwarded: AtomicU64,
    dropped: AtomicU64,
    queue_drops: AtomicU64,
}

impl LossyStats {
    pub fn forwarded(&self) -> u64 {
        self.forwarded.load(Ordering::Relaxed)
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn queue_drops(&self) -> u64 {
        self.queue_drops.load(Ordering::Relaxed)
    }
}

#[derive(Debug)]
pub struct UdpLossy {
    addr: SocketAddr,
    stats: Arc<LossyStats>,
    controls: Arc<Controls>,
    task: JoinHandle<()>,
}

#[derive(Debug, Default)]
struct Controls {
    extra_delay_us: AtomicU64,
    cut: AtomicBool,
}

impl Drop for UdpLossy {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl UdpLossy {
    pub async fn start(target: SocketAddr, config: LossyConfig) -> io::Result<Self> {
        let local: SocketAddr = if target.is_ipv6() {
            (Ipv6Addr::LOCALHOST, 0).into()
        } else {
            (Ipv4Addr::LOCALHOST, 0).into()
        };
        let socket = UdpSocket::bind(local).await?;
        let addr = socket.local_addr()?;
        let stats = Arc::new(LossyStats::default());
        let controls = Arc::new(Controls::default());
        let task = tokio::spawn(link::run(
            socket,
            target,
            config,
            Arc::clone(&stats),
            Arc::clone(&controls),
        ));
        Ok(Self {
            addr,
            stats,
            controls,
            task,
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn stats(&self) -> &LossyStats {
        &self.stats
    }

    pub fn set_extra_delay_to_client(&self, delay: Duration) {
        self.controls
            .extra_delay_us
            .store(delay.as_micros() as u64, Ordering::Relaxed);
    }

    pub fn set_cut(&self, cut: bool) {
        self.controls.cut.store(cut, Ordering::Relaxed);
    }
}
