use std::time::{Duration, Instant};

pub(crate) const SILENCE: Duration = Duration::from_millis(200);
pub(crate) const MAX_WAIT: Duration = Duration::from_millis(3200);
const STALLED_AT: u32 = 2;
const RENEGOTIATE_AT: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Probe {
    Keyframe,
    Renegotiate,
}

#[derive(Debug)]
pub(crate) struct SilentVideo {
    last_frame: Option<Instant>,
    probe_at: Instant,
    wait: Duration,
    unanswered: u32,
}

impl SilentVideo {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            last_frame: None,
            probe_at: now + SILENCE,
            wait: SILENCE,
            unanswered: 0,
        }
    }

    pub(crate) fn on_frame(&mut self, at: Instant) {
        if self
            .last_frame
            .is_some_and(|last| at.saturating_duration_since(last) < SILENCE)
        {
            self.wait = SILENCE;
        }
        self.last_frame = Some(at);
        self.unanswered = 0;
        self.probe_at = at + self.wait;
    }

    pub(crate) fn poll(&mut self, now: Instant, watching: bool) -> Option<Probe> {
        if !watching {
            *self = Self::new(now);
            return None;
        }
        if self.last_frame.is_none() || now < self.probe_at {
            return None;
        }
        self.wait = (self.wait * 2).min(MAX_WAIT);
        self.probe_at = now + self.wait;
        self.unanswered += 1;
        Some(if self.unanswered == RENEGOTIATE_AT {
            Probe::Renegotiate
        } else {
            Probe::Keyframe
        })
    }

    pub(crate) fn stalled(&self) -> bool {
        self.unanswered >= STALLED_AT
    }

    pub(crate) fn silence(&self, now: Instant) -> Duration {
        self.last_frame
            .map_or(Duration::ZERO, |last| now.saturating_duration_since(last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: Duration = Duration::from_millis(100);

    fn probes(watch: &mut SilentVideo, from: Instant, span: Duration) -> Vec<(u128, Probe)> {
        (0..=span.as_millis() / TICK.as_millis())
            .filter_map(|tick| {
                let at = from + TICK * tick as u32;
                Some(((at - from).as_millis(), watch.poll(at, true)?))
            })
            .collect()
    }

    #[test]
    fn nothing_is_asked_before_the_first_frame_or_while_not_watching() {
        let start = Instant::now();
        let mut watch = SilentVideo::new(start);
        assert!(probes(&mut watch, start, Duration::from_secs(10)).is_empty());
        watch.on_frame(start);
        assert_eq!(watch.poll(start + Duration::from_secs(10), false), None);
        assert_eq!(
            watch.poll(start + Duration::from_secs(10) + TICK, true),
            None
        );
    }

    #[test]
    fn a_flowing_track_is_never_probed() {
        let start = Instant::now();
        let mut watch = SilentVideo::new(start);
        for frame in 0..600u32 {
            let at = start + Duration::from_millis(16) * frame;
            watch.on_frame(at);
            assert_eq!(watch.poll(at, true), None);
        }
        assert!(!watch.stalled());
    }

    #[test]
    fn a_silent_track_is_probed_with_backoff_and_renegotiated() {
        let start = Instant::now();
        let mut watch = SilentVideo::new(start);
        watch.on_frame(start);
        let seen = probes(&mut watch, start, Duration::from_secs(10));
        assert_eq!(
            seen,
            [
                (200, Probe::Keyframe),
                (600, Probe::Keyframe),
                (1400, Probe::Renegotiate),
                (3000, Probe::Keyframe),
                (6200, Probe::Keyframe),
                (9400, Probe::Keyframe),
            ]
        );
        assert!(watch.stalled());
        let back = start + Duration::from_secs(10);
        assert_eq!(watch.silence(back), Duration::from_secs(10));
        watch.on_frame(back);
        assert!(!watch.stalled());
    }

    #[test]
    fn the_first_unanswered_probe_reports_the_stall() {
        let start = Instant::now();
        let mut watch = SilentVideo::new(start);
        watch.on_frame(start);
        assert_eq!(watch.poll(start + SILENCE, true), Some(Probe::Keyframe));
        assert!(!watch.stalled());
        assert_eq!(watch.poll(start + SILENCE * 3, true), Some(Probe::Keyframe));
        assert!(watch.stalled());
    }

    #[test]
    fn answered_probes_on_a_still_screen_space_out_and_never_report_a_stall() {
        let start = Instant::now();
        let mut watch = SilentVideo::new(start);
        watch.on_frame(start);
        let mut asked = Vec::new();
        let mut at = start;
        while at < start + Duration::from_secs(20) {
            at += TICK;
            if watch.poll(at, true).is_some() {
                assert!(!watch.stalled());
                asked.push((at - start).as_millis());
                watch.on_frame(at + Duration::from_millis(20));
            }
        }
        let gaps: Vec<u128> = asked.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(gaps.windows(2).all(|pair| pair[0] <= pair[1]), "{gaps:?}");
        assert!(
            gaps.last().is_some_and(|gap| *gap >= MAX_WAIT.as_millis()),
            "{gaps:?}"
        );
    }

    #[test]
    fn motion_after_a_still_screen_restores_the_short_wait() {
        let start = Instant::now();
        let mut watch = SilentVideo::new(start);
        watch.on_frame(start);
        assert!(watch.poll(start + SILENCE, true).is_some());
        let moving = start + Duration::from_secs(1);
        watch.on_frame(moving);
        watch.on_frame(moving + Duration::from_millis(16));
        assert_eq!(watch.poll(moving + SILENCE, true), None);
        assert_eq!(
            watch.poll(moving + Duration::from_millis(16) + SILENCE, true),
            Some(Probe::Keyframe)
        );
    }
}
