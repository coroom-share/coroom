use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameClock {
    Compositor,
    Desktop,
    Monitor(Option<Duration>),
}

impl FrameClock {
    pub fn period(millihertz: Option<u32>) -> Option<Duration> {
        millihertz
            .filter(|&mhz| mhz > 0)
            .map(|mhz| Duration::from_secs_f64(1000.0 / f64::from(mhz)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextFrame {
    Request,
    At(Instant),
    WithVideo { fallback: Instant },
    Never,
}

pub fn next_frame(
    clock: FrameClock,
    now: Instant,
    last: Instant,
    video: Option<Duration>,
    vblank: impl FnOnce(Instant) -> Option<Instant>,
) -> NextFrame {
    if let Some(interval) = video {
        return NextFrame::WithVideo {
            fallback: now + interval * 2,
        };
    }
    match clock {
        FrameClock::Compositor => NextFrame::Request,
        FrameClock::Desktop => vblank(now).map_or(NextFrame::Never, NextFrame::At),
        FrameClock::Monitor(Some(period)) => NextFrame::At((last + period).max(now)),
        FrameClock::Monitor(None) => NextFrame::Never,
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn desktop_vblank(now: Instant) -> Option<Instant> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWM_TIMING_INFO, DwmGetCompositionTimingInfo};
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

    let mut info = DWM_TIMING_INFO {
        cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    let (mut counter, mut frequency) = (0_i64, 0_i64);
    unsafe {
        DwmGetCompositionTimingInfo(HWND::default(), &mut info).ok()?;
        QueryPerformanceCounter(&mut counter).ok()?;
        QueryPerformanceFrequency(&mut frequency).ok()?;
    }
    let ahead = vblank_ahead(
        u64::try_from(counter).ok()?,
        info.qpcVBlank,
        info.qpcRefreshPeriod,
    )?;
    let frequency = u64::try_from(frequency).ok().filter(|&f| f > 0)?;
    Some(now + Duration::from_secs_f64(ahead as f64 / frequency as f64))
}

#[cfg(not(target_os = "windows"))]
pub fn desktop_vblank(_now: Instant) -> Option<Instant> {
    None
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn vblank_ahead(counter: u64, vblank: u64, period: u64) -> Option<u64> {
    if period == 0 {
        return None;
    }
    if vblank > counter {
        return Some(vblank - counter);
    }
    let elapsed = (counter - vblank) % period;
    Some(period - elapsed)
}

#[derive(Debug, Clone, Default)]
pub struct DrawTimes {
    samples: VecDeque<u64>,
}

impl DrawTimes {
    pub const WINDOW: usize = 600;

    pub fn record(&mut self, took: Duration) {
        if self.samples.len() == Self::WINDOW {
            self.samples.pop_front();
        }
        self.samples
            .push_back(u64::try_from(took.as_micros()).unwrap_or(u64::MAX));
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn p50_p95(&self) -> Option<(u64, u64)> {
        if self.samples.is_empty() {
            return None;
        }
        let mut sorted: Vec<u64> = self.samples.iter().copied().collect();
        sorted.sort_unstable();
        Some((
            coroom_session::latency::nearest_rank(&sorted, 50.0),
            coroom_session::latency::nearest_rank(&sorted, 95.0),
        ))
    }
}

#[cfg(test)]
mod tests;
