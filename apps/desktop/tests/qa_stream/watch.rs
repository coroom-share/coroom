use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coroom_session::latency::LatencySummary;
use coroom_session::loopback::{DecodedFrame, FrameSink, SinkError};
use coroom_session::remote::RemoteSession;

#[derive(Clone, Default)]
pub struct Seen {
    frames: Arc<AtomicU64>,
    last: Arc<Mutex<(u32, u32)>>,
}

impl Seen {
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }

    pub fn size(&self) -> (u32, u32) {
        *self.last.lock().unwrap_or_else(|p| p.into_inner())
    }
}

pub struct SeenSink(pub Seen);

impl FrameSink for SeenSink {
    fn present(&mut self, frame: DecodedFrame) -> Result<(), SinkError> {
        *self.0.last.lock().unwrap_or_else(|p| p.into_inner()) =
            (frame.frame.width, frame.frame.height);
        self.0.frames.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

pub fn advance(
    host: &RemoteSession,
    guest: &RemoteSession,
    seen: &Seen,
    more: u64,
    size: Option<(u32, u32)>,
    limit: Duration,
) -> Result<Duration, String> {
    let started = Instant::now();
    let mut base = seen.frames();
    let mut matched = size.is_none();
    loop {
        if host.is_finished() {
            return Err(format!("the host finished: {:?}", host.end_reason()));
        }
        if guest.is_finished() {
            return Err(format!("the guest finished: {:?}", guest.end_reason()));
        }
        if !matched && Some(seen.size()) == size {
            matched = true;
            base = seen.frames();
        }
        if matched && seen.frames() >= base + more {
            return Ok(started.elapsed());
        }
        if started.elapsed() > limit {
            return Err(format!(
                "in {limit:?} only {} more frames, last size {:?} (expected {size:?})",
                seen.frames().saturating_sub(base),
                seen.size()
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn check(failures: &mut Vec<String>, what: &str, result: Result<Duration, String>) {
    match result {
        Ok(took) => println!("{what}: ok in {took:?}"),
        Err(err) => {
            println!("{what}: FAILED {err}");
            failures.push(format!("{what}: {err}"));
        }
    }
}

pub fn note(failures: &mut Vec<String>, what: &str, result: Result<(), String>) {
    match result {
        Ok(()) => println!("{what}: ok"),
        Err(err) => {
            println!("{what}: FAILED {err}");
            failures.push(format!("{what}: {err}"));
        }
    }
}

pub fn assert_none(failures: &[String], what: &str) {
    assert!(failures.is_empty(), "{what}:\n{}", failures.join("\n"));
}

fn ms(us: u64) -> f64 {
    us as f64 / 1000.0
}

pub fn line(summary: &LatencySummary) -> String {
    format!(
        "{} · {:.1} fps · {:.0} kbit/s · total p50 {:.1} / p95 {:.1} / max {:.1} ms · drops {} · decode errors {}",
        summary.video.as_deref().unwrap_or("?"),
        summary.fps,
        summary.bitrate_kbps,
        ms(summary.total.p50_us),
        ms(summary.total.p95_us),
        ms(summary.total.max_us),
        summary.drops_total,
        summary.decode_errors
    )
}
