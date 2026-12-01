use std::time::{Duration, Instant};

use super::MediaSender;
use crate::media::STALE_QUEUE;
use crate::media::pacing::pacing_pace;
use crate::media::repair::{FEC_FLOOR_MIN_OBJECTS, FEC_FLOOR_RTT_INTERVALS};

impl MediaSender {
    pub fn send_queue_delay(&self) -> Duration {
        let queued = self.conn.datagram_queued_bytes() as f64;
        let rate = f64::from(self.target_kbps().max(1)) * 1000.0 / 8.0;
        Duration::from_secs_f64(queued / rate)
    }

    pub fn stalled(&self) -> bool {
        let now = Instant::now();
        self.send_queue_delay() > STALE_QUEUE
            || self.state.lock().is_ok_and(|state| {
                state
                    .limiting()
                    .is_some_and(|source| source.rate.queue_delay_at(now) > STALE_QUEUE)
            })
    }

    pub fn encoder_target_kbps(&self) -> u32 {
        let target = f64::from(self.target_kbps());
        let mut ratio = self.repair_ratio();
        if self.fec_floor() {
            let objects = self.state.lock().map_or(0.0, |state| state.video_objects);
            if objects >= FEC_FLOOR_MIN_OBJECTS as f64 {
                ratio = ratio.max(1.0 / objects);
            }
        }
        ((target / (1.0 + ratio)).round() as u32).max(1)
    }

    pub fn fec_floor(&self) -> bool {
        self.guest_rtt()
            .is_some_and(|rtt| rtt > self.frame_interval().mul_f64(FEC_FLOOR_RTT_INTERVALS))
    }

    pub fn guest_rtt(&self) -> Option<Duration> {
        Some(self.conn.rtt())
    }

    pub fn pacing_plan(&self) -> (u32, bool) {
        let (pace, headroom, _) = self.pacing_plan_capped();
        (pace, headroom)
    }

    pub fn pacing_kbps(&self) -> u32 {
        self.pacing_plan().0
    }

    pub(super) fn pacing_plan_capped(&self) -> (u32, bool, bool) {
        let target = self.target_kbps();
        let gain = self.config.pacing.gain;
        let unmeasured = || {
            let (pace, headroom) = pacing_pace(target, None, 0.0, gain);
            (pace, headroom, false)
        };
        let Ok(mut state) = self.state.lock() else {
            return unmeasured();
        };
        let Some((probe, estimate)) = state.limiting().map(|source| {
            (
                source.probe.and_then(|probe| probe.kbps()),
                source.rate.estimate_kbps(),
            )
        }) else {
            return unmeasured();
        };
        let (pace, headroom) = pacing_pace(target, probe, estimate, gain);
        let natural = (f64::from(target) / self.config.pacing.share).max(f64::from(pace));
        let mut cap: Option<u32> = None;
        for source in &mut state.sources {
            source.rate.note_pace(natural.round() as u32);
            if let Some(source_cap) = source.rate.burst_cap_kbps() {
                cap = Some(cap.map_or(source_cap, |cap| cap.min(source_cap)));
            }
        }
        match cap {
            Some(cap) => (cap, false, true),
            None => (pace, headroom, false),
        }
    }
}
