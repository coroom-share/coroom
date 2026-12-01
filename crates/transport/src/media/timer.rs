use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use bytes::Bytes;
use tokio::time::Instant;
use tracing::debug;

use crate::TransportError;
use crate::quic::PeerConnection;

const MIN_PACING_WAIT: Duration = Duration::from_micros(500);

const MAX_TIMER_LAG: Duration = Duration::from_millis(50);

#[derive(Debug, Default)]
pub struct TimerLag {
    lag_us: AtomicU32,
}

impl TimerLag {
    pub const fn new() -> Self {
        Self {
            lag_us: AtomicU32::new(0),
        }
    }

    pub fn get(&self) -> Duration {
        Duration::from_micros(u64::from(self.lag_us.load(Ordering::Relaxed)))
    }

    pub fn observe(&self, due: Instant, woke: Instant) {
        let late = woke.saturating_duration_since(due).min(MAX_TIMER_LAG);
        let late = u32::try_from(late.as_micros()).unwrap_or(u32::MAX);
        self.update(|lag| lag - lag / 4 + late / 4);
    }

    pub fn decay(&self) {
        self.update(|lag| lag - lag / 8);
    }

    fn update(&self, step: impl Fn(u32) -> u32) {
        let _ = self
            .lag_us
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |lag| Some(step(lag)));
    }

    pub fn worth_waiting(&self, now: Instant, due: Instant) -> bool {
        due.saturating_duration_since(now) > self.get().max(MIN_PACING_WAIT)
    }
}

pub(super) async fn send_paced(
    conn: &PeerConnection,
    packets: Vec<Bytes>,
    pacing: Duration,
    group: u32,
    lag: &TimerLag,
) -> Result<usize, TransportError> {
    let n = packets.len() as u32;
    let start = Instant::now();
    let mut sent = 0;
    let mut slept = false;
    for (i, packet) in packets.into_iter().enumerate() {
        let due = start + pacing * i as u32 / n.max(1);
        if lag.worth_waiting(Instant::now(), due) {
            tokio::time::sleep_until(due).await;
            lag.observe(due, Instant::now());
            slept = true;
        }
        match conn.send_datagram(packet) {
            Ok(()) => sent += 1,
            Err(TransportError::Datagram(quinn::SendDatagramError::TooLarge)) => {
                debug!(group, "datagram larger than the current MTU; dropped");
            }
            Err(err) => return Err(err),
        }
    }
    if !slept && n > 1 {
        lag.decay();
    }
    Ok(sent)
}

#[cfg(test)]
mod tests;
