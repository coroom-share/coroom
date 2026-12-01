use std::time::{Duration, Instant};

use wasapi::{AudioClient, AudioClock};

use crate::SAMPLE_RATE_HZ;

pub(super) struct DeviceClock {
    clock: AudioClock,
    frequency: u64,
}

impl DeviceClock {
    pub(super) fn new(client: &AudioClient) -> Option<Self> {
        let clock = client.get_audioclock().ok()?;
        let frequency = clock.get_frequency().ok().filter(|f| *f > 0)?;
        Some(Self { clock, frequency })
    }

    pub(super) fn read(&self) -> Option<(u64, u64, Instant)> {
        let before = Instant::now();
        let (position, qpc) = self.clock.get_position().ok()?;
        let after = Instant::now();
        let frames = u128::from(position) * u128::from(SAMPLE_RATE_HZ) / u128::from(self.frequency);
        Some((frames as u64, qpc, before + (after - before) / 2))
    }
}

#[allow(unsafe_code)]
pub(super) fn stream_latency(client: &AudioClient) -> Option<Duration> {
    let hns = unsafe { client.as_iaudioclient().GetStreamLatency() }.ok()?;
    u64::try_from(hns)
        .ok()
        .filter(|hns| *hns > 0)
        .map(|hns| Duration::from_nanos(hns * 100))
}

pub(super) fn qpc_to_instant(qpc: u64, reference: (u64, Instant)) -> Option<Instant> {
    let (ref_qpc, ref_at) = reference;
    if qpc <= ref_qpc {
        ref_at.checked_sub(Duration::from_nanos((ref_qpc - qpc).saturating_mul(100)))
    } else {
        ref_at.checked_add(Duration::from_nanos((qpc - ref_qpc).saturating_mul(100)))
    }
}

pub(super) fn capture_gap(expected: Option<u64>, index: u64, discontinuity: bool) -> Option<u64> {
    let expected = expected.filter(|_| discontinuity)?;
    index.checked_sub(expected).filter(|gap| *gap > 0)
}

pub(super) fn duration_frames(duration: Duration) -> usize {
    (duration.as_micros() * u128::from(SAMPLE_RATE_HZ) / 1_000_000) as usize
}

pub(super) fn frames_duration(frames: u64) -> Duration {
    Duration::from_micros(frames * 1_000_000 / u64::from(SAMPLE_RATE_HZ))
}
