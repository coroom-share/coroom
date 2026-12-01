pub const MARGIN_WINDOW: usize = 500;

pub fn hns_to_frames(hns: i64) -> usize {
    let hns = u64::try_from(hns).unwrap_or(0);
    (hns * u64::from(crate::SAMPLE_RATE_HZ)).div_ceil(10_000_000) as usize
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pacing {
    pub buffer: usize,
    pub period: usize,
    pub target: usize,
    pub margin: usize,
    level: Option<usize>,
    window_max: usize,
    previous_max: Option<usize>,
    events: usize,
}

impl Pacing {
    pub fn new(buffer: usize, period: usize) -> Self {
        let period = if period == 0 {
            crate::SAMPLES_PER_CHANNEL
        } else {
            period
        };
        let mut pacing = Self {
            buffer,
            period,
            target: 0,
            margin: period,
            level: None,
            window_max: 0,
            previous_max: None,
            events: 0,
        };
        pacing.update_target();
        pacing
    }

    fn update_target(&mut self) {
        self.target = (self.period + self.margin).min(self.buffer);
    }

    pub fn prefill(&mut self) -> usize {
        let frames = self.period.min(self.buffer);
        self.level = Some(frames);
        frames
    }

    pub fn frames_to_write(&mut self, padding: usize, elapsed: usize) -> usize {
        if let Some(level) = self.level {
            let consumed = if padding == 0 {
                level.max(elapsed)
            } else {
                level.saturating_sub(padding)
            };
            self.observe(consumed.saturating_sub(self.period));
        }
        let frames = self
            .target
            .saturating_sub(padding)
            .min(self.buffer.saturating_sub(padding));
        self.level = Some(padding + frames);
        frames
    }

    fn observe(&mut self, excess: usize) {
        self.window_max = self.window_max.max(excess);
        self.events += 1;
        if self.events >= MARGIN_WINDOW {
            self.previous_max = Some(self.window_max);
            self.window_max = 0;
            self.events = 0;
        }
        self.margin = match self.previous_max {
            Some(previous) => previous.max(self.window_max),
            None => self.period + self.window_max,
        };
        self.update_target();
    }
}

#[cfg(test)]
mod tests;
