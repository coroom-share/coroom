use std::time::{Duration, Instant};

use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

pub(super) fn instant_from_qpc(relative: Duration, now: Instant) -> Option<Instant> {
    let (mut counter, mut frequency) = (0i64, 0i64);
    unsafe {
        QueryPerformanceCounter(&mut counter).ok()?;
        QueryPerformanceFrequency(&mut frequency).ok()?;
    }
    let frequency = u64::try_from(frequency).ok().filter(|f| *f > 0)?;
    let counter = u64::try_from(counter).ok()?;
    let seconds = counter / frequency;
    let nanos = (counter % frequency) * 1_000_000_000 / frequency;
    let qpc_now = Duration::new(seconds, u32::try_from(nanos).ok()?);
    let age = qpc_now.checked_sub(relative)?;
    (age <= Duration::from_secs(1))
        .then(|| now.checked_sub(age))
        .flatten()
}
