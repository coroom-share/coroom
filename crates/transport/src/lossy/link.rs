use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::time::Instant;

use super::{Controls, LossyConfig, LossyStats};

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self((z ^ (z >> 31)).max(1))
    }

    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let value = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (value >> 11) as f64 / (1u64 << 53) as f64
    }
}

struct Pending {
    at: Instant,
    seq: u64,
    to: SocketAddr,
    data: Vec<u8>,
}

impl PartialEq for Pending {
    fn eq(&self, other: &Self) -> bool {
        (self.at, self.seq) == (other.at, other.seq)
    }
}

impl Eq for Pending {}

impl PartialOrd for Pending {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Pending {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.at, self.seq).cmp(&(other.at, other.seq))
    }
}

pub(super) async fn run(
    socket: UdpSocket,
    target: SocketAddr,
    config: LossyConfig,
    stats: Arc<LossyStats>,
    controls: Arc<Controls>,
) {
    let mut rng = Rng::new(config.seed);
    let started = Instant::now();
    let mut queue: BinaryHeap<Reverse<Pending>> = BinaryHeap::new();
    let mut client: Option<SocketAddr> = None;
    let mut link_free = [Instant::now(), Instant::now()];
    let mut seq = 0u64;
    let mut buffer = vec![0u8; 65_536];
    loop {
        let next = queue.peek().map(|Reverse(pending)| pending.at);
        tokio::select! {
            received = socket.recv_from(&mut buffer) => {
                let Ok((len, from)) = received else { continue };
                let (to, direction) = if from == target {
                    match client {
                        Some(client) => (client, 1),
                        None => continue,
                    }
                } else {
                    client = Some(from);
                    (target, 0)
                };
                let cut = controls.cut.load(Ordering::Relaxed)
                    || config.outages.is_some_and(|o| o.active(started.elapsed()));
                if cut || rng.next_f64() < config.loss {
                    stats.dropped.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                let now = Instant::now();
                let mut at = now;
                if let Some(rate) = config.rate_bps.filter(|rate| *rate > 0) {
                    let start = link_free[direction].max(now);
                    if start.duration_since(now) > config.queue_limit {
                        stats.queue_drops.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    let serialization = Duration::from_secs_f64(len as f64 * 8.0 / rate as f64);
                    link_free[direction] = start + serialization;
                    at = link_free[direction];
                }
                let jitter = config.jitter.as_secs_f64() * (2.0 * rng.next_f64() - 1.0);
                let delay = (config.delay.as_secs_f64() + jitter).max(0.0);
                at += Duration::from_secs_f64(delay);
                if direction == 1 {
                    at += Duration::from_micros(controls.extra_delay_us.load(Ordering::Relaxed));
                }
                seq += 1;
                queue.push(Reverse(Pending { at, seq, to, data: buffer[..len].to_vec() }));
            }
            () = async {
                match next {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending::<()>().await,
                }
            } => {
                let now = Instant::now();
                while queue.peek().is_some_and(|Reverse(pending)| pending.at <= now) {
                    if let Some(Reverse(pending)) = queue.pop()
                        && socket.send_to(&pending.data, pending.to).await.is_ok()
                    {
                        stats.forwarded.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
    }
}
