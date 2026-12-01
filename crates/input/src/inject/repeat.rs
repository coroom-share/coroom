use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRepeat {
    pub(super) delay: Duration,
    pub(super) interval: Duration,
    pub(super) current: Option<(u16, Instant)>,
}

impl KeyRepeat {
    pub fn new(delay: Duration, interval: Duration) -> Self {
        Self {
            delay,
            interval: interval.max(Duration::from_millis(1)),
            current: None,
        }
    }

    pub fn from_windows_settings(delay: u32, speed: u32) -> Self {
        let delay_ms = 250 * (u64::from(delay.min(3)) + 1);
        let per_second = 2.5 + 27.5 * f64::from(speed.min(31)) / 31.0;
        Self::new(
            Duration::from_millis(delay_ms),
            Duration::from_secs_f64(1.0 / per_second),
        )
    }

    pub fn set_timing(&mut self, delay: Duration, interval: Duration) {
        self.delay = delay;
        self.interval = interval.max(Duration::from_millis(1));
    }

    pub fn timing(&self) -> (Duration, Duration) {
        (self.delay, self.interval)
    }

    pub fn repeats(code: u16) -> bool {
        !matches!(
            code,
            codes::KEY_LEFTSHIFT
                | codes::KEY_RIGHTSHIFT
                | codes::KEY_LEFTCTRL
                | codes::KEY_RIGHTCTRL
                | codes::KEY_LEFTALT
                | codes::KEY_RIGHTALT
                | codes::KEY_LEFTMETA
                | codes::KEY_RIGHTMETA
                | codes::KEY_CAPSLOCK
                | codes::KEY_NUMLOCK
                | codes::KEY_SCROLLLOCK
        )
    }

    pub fn pressed(&mut self, code: u16, now: Instant) {
        self.current = Self::repeats(code).then_some((code, now + self.delay));
    }

    pub fn released(&mut self, code: u16) {
        if self.current.is_some_and(|(current, _)| current == code) {
            self.current = None;
        }
    }

    pub fn clear(&mut self) {
        self.current = None;
    }

    pub fn due(&mut self, now: Instant) -> Option<u16> {
        let (code, at) = self.current.as_mut()?;
        if now < *at {
            return None;
        }
        *at = (*at + self.interval).max(now + self.interval / 2);
        Some(*code)
    }

    pub fn next(&self) -> Option<Instant> {
        self.current.map(|(_, at)| at)
    }
}
