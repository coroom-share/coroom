mod check;
#[path = "../common/mod.rs"]
mod common;
mod session;

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use check::check;

const MAX_KBPS: u32 = 10_000;
const CAPTURE: (u32, u32) = (1920, 1080);
const SECONDS: u64 = 2;
const LATENCY_SECONDS: u64 = 5;
const SESSION_LIMIT: Duration = Duration::from_secs(90);
const TIMER_SLACK: Duration = Duration::from_millis(2);

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct Profile {
    name: &'static str,
    fps: u32,
}

const AT_60: Profile = Profile {
    name: "60 fps",
    fps: 60,
};
const AT_30: Profile = Profile {
    name: "30 fps",
    fps: 30,
};

#[test]
fn a_60_fps_the_probe_measures_headroom_above_the_cap() {
    check(&AT_60, false);
}

#[test]
fn b_30_fps_the_probe_measures_headroom_above_the_cap() {
    check(&AT_30, false);
}

#[test]
#[ignore = "sensitive to CPU load; reference PC battery"]
fn c_60_fps_frames_leave_at_the_measured_rate_not_at_the_cap() {
    check(&AT_60, true);
}

#[test]
#[ignore = "sensitive to CPU load; reference PC battery"]
fn d_30_fps_frames_leave_at_the_measured_rate_not_at_the_cap() {
    check(&AT_30, true);
}
