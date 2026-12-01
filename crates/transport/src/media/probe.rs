use std::time::Duration;

pub const PROBE_PACKETS: u16 = 64;

pub const CHECK_PROBE_PACKETS: u16 = 16;

pub const PROBE_TRAINS: u32 = 4;

pub const PROBE_POLL: Duration = Duration::from_millis(250);

pub const PROBE_SPACING: Duration = Duration::from_millis(100);

pub const PROBE_MAX_PACE_KBPS: u32 = 100_000;

pub const PROBE_PACE_GAIN: u32 = 10;

pub const PROBE_PACE_TOLERANCE: f64 = 2.0;

pub const PROBE_TIMEOUT: Duration = Duration::from_millis(500);

pub(super) const PROBE_PACES_REMEMBERED: usize = 16;

pub(super) const MAX_OPEN_PROBES: usize = 8;

pub fn startup_probe_paces(max_kbps: u32) -> [u32; PROBE_TRAINS as usize] {
    let top = probe_pace_kbps(max_kbps);
    [top / 8, top / 4, top / 2, top].map(|pace| pace.max(1))
}

pub fn probe_pace_kbps(max_kbps: u32) -> u32 {
    max_kbps
        .max(1)
        .saturating_mul(PROBE_PACE_GAIN)
        .min(PROBE_MAX_PACE_KBPS)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeOutcome {
    pub train: u32,
    pub sent: u16,
    pub received: u16,
    pub bytes: u32,
    pub span: Duration,
}

impl ProbeOutcome {
    fn counted_bytes(&self) -> f64 {
        f64::from(self.bytes) * f64::from(self.received - 1) / f64::from(self.received)
    }

    pub fn kbps(&self) -> Option<u32> {
        if self.received < 2 || self.span.is_zero() {
            return None;
        }
        Some((self.counted_bytes() * 8.0 / 1000.0 / self.span.as_secs_f64()).round() as u32)
    }

    pub fn lost(&self) -> u16 {
        self.sent.saturating_sub(self.received)
    }

    pub fn checked_kbps(&self, pace_kbps: Option<u32>) -> Option<u32> {
        let kbps = self.kbps()?;
        let Some(pace) = pace_kbps.filter(|pace| *pace > 0) else {
            return Some(kbps);
        };
        if f64::from(kbps) > f64::from(pace) * PROBE_PACE_TOLERANCE {
            return None;
        }
        Some(kbps.min(pace))
    }
}

pub(super) fn span_for(outcome: ProbeOutcome, kbps: u32) -> Duration {
    if outcome.kbps() == Some(kbps) || outcome.received < 2 || kbps == 0 {
        return outcome.span;
    }
    Duration::from_secs_f64(outcome.counted_bytes() * 8.0 / 1000.0 / f64::from(kbps))
}

#[cfg(test)]
mod tests;
