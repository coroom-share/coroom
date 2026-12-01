use std::time::Duration;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone)]
pub(crate) struct FramePacer {
    period: Duration,
    next: Option<Duration>,
    last: Option<Duration>,
    interval: Option<Duration>,
}

impl FramePacer {
    pub(crate) fn new(fps: u32) -> Self {
        Self {
            period: Duration::from_secs(1) / fps.max(1),
            next: None,
            last: None,
            interval: None,
        }
    }

    fn tolerance(&self) -> Duration {
        let floor = self.period / 8;
        self.interval.map_or(floor, |interval| {
            (interval / 2).clamp(floor, self.period / 2)
        })
    }

    fn measure(&mut self, at: Duration) {
        if let Some(last) = self.last
            && let Some(gap) = at.checked_sub(last)
            && !gap.is_zero()
            && gap <= self.period * 4
        {
            self.interval = Some(match self.interval {
                Some(interval) => (interval * 7 + gap) / 8,
                None => gap,
            });
        }
        self.last = Some(at);
    }

    pub(crate) fn accept(&mut self, at: Duration) -> bool {
        self.measure(at);
        let Some(next) = self.next else {
            self.next = Some(at + self.period);
            return true;
        };
        if at + self.tolerance() < next {
            return false;
        }
        let ideal = next + self.period;
        self.next = Some(if at >= next + self.period {
            at + self.period
        } else {
            ideal
        });
        true
    }
}
