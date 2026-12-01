use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub struct StallWatch {
    stalls: Mutex<Vec<(Instant, Instant)>>,
}

const STALL_TICK: Duration = Duration::from_millis(2);

const STALL_MIN: Duration = Duration::from_millis(20);

pub fn stall_watch() -> &'static StallWatch {
    static WATCH: OnceLock<&'static StallWatch> = OnceLock::new();
    WATCH.get_or_init(|| {
        let watch: &'static StallWatch = Box::leak(Box::new(StallWatch {
            stalls: Mutex::new(Vec::new()),
        }));
        std::thread::Builder::new()
            .name("stall-watch".into())
            .spawn(move || {
                loop {
                    let before = Instant::now();
                    std::thread::sleep(STALL_TICK);
                    let after = Instant::now();
                    if after - before > STALL_TICK + STALL_MIN
                        && let Ok(mut stalls) = watch.stalls.lock()
                    {
                        stalls.push((before + STALL_TICK, after));
                    }
                }
            })
            .expect("stall watch thread");
        watch
    })
}

pub fn stalled_between(from: Instant, to: Instant) -> Duration {
    let Ok(stalls) = stall_watch().stalls.lock() else {
        return Duration::ZERO;
    };
    stalls
        .iter()
        .map(|&(start, end)| end.min(to).saturating_duration_since(start.max(from)))
        .sum()
}
