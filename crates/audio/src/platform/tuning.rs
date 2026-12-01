use std::time::Duration;

const NANOS_PER_SEC: i128 = 1_000_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BufferTuner {
    step: usize,
    capacity: usize,
    size: usize,
    xruns: u64,
}

impl BufferTuner {
    pub(crate) fn new(burst: usize, capacity: usize, current: usize) -> Self {
        let step = if burst > 0 { burst } else { current.max(1) };
        let capacity = if capacity > 0 { capacity } else { usize::MAX };
        Self {
            step,
            capacity,
            size: step.min(capacity),
            xruns: 0,
        }
    }

    pub(crate) fn size(&self) -> usize {
        self.size
    }

    pub(crate) fn granted(&mut self, frames: usize) {
        if frames > 0 {
            self.size = frames.min(self.capacity);
        }
    }

    pub(crate) fn observe(&mut self, xruns: u64) -> Option<usize> {
        if xruns <= self.xruns {
            return None;
        }
        self.xruns = xruns;
        if self.size >= self.capacity {
            return None;
        }
        self.size = self.size.saturating_add(self.step).min(self.capacity);
        Some(self.size)
    }
}

fn frame_time_ns(stamp_frame: i64, stamp_ns: i64, frame: i64, rate: u32) -> Option<i128> {
    if rate == 0 {
        return None;
    }
    let frames = i128::from(frame) - i128::from(stamp_frame);
    Some(i128::from(stamp_ns) + frames * NANOS_PER_SEC / i128::from(rate))
}

fn nanos(value: i128) -> Duration {
    Duration::from_nanos(u64::try_from(value.max(0)).unwrap_or(u64::MAX))
}

pub(crate) fn time_until_presented(
    stamp_frame: i64,
    stamp_ns: i64,
    frame: i64,
    now_ns: i64,
    rate: u32,
) -> Option<Duration> {
    let at = frame_time_ns(stamp_frame, stamp_ns, frame, rate)?;
    Some(nanos(at - i128::from(now_ns)))
}

pub(crate) fn time_since_captured(
    stamp_frame: i64,
    stamp_ns: i64,
    frame: i64,
    now_ns: i64,
    rate: u32,
) -> Option<Duration> {
    let at = frame_time_ns(stamp_frame, stamp_ns, frame, rate)?;
    Some(nanos(i128::from(now_ns) - at))
}

pub(crate) fn capture_backlog(available: i64, frame: usize) -> usize {
    let available = usize::try_from(available).unwrap_or(0);
    if frame == 0 || available <= frame * 3 {
        0
    } else {
        available - frame * 2
    }
}

pub(crate) fn frames_or_error(code: i32) -> Result<usize, i32> {
    usize::try_from(code).map_err(|_| code)
}

pub(crate) fn parse_device_id(name: &str) -> Option<i32> {
    name.trim().parse::<i32>().ok().filter(|id| *id > 0)
}

#[cfg(test)]
mod tests;
