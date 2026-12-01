use std::time::Duration;

use coroom_testkit::timing_assert;
use coroom_transport::media::{FRAME_PACING_SHARE, PACING_GAIN};
use coroom_transport::rate::PROBE_START_SHARE;

use crate::common::TestServer;
use crate::{LATENCY_SECONDS, MAX_KBPS, Profile, SECONDS, TIMER_SLACK, serial, session};

fn at(bits: f64, kbps: f64) -> Duration {
    Duration::from_secs_f64(bits / (kbps * 1000.0))
}

pub fn check(profile: &Profile, latency: bool) {
    let _serial = serial();
    let server = TestServer::start();
    let seconds = if latency { LATENCY_SECONDS } else { SECONDS };
    let measured = session::run(&server, profile, seconds);
    drop(server);
    let frames = u64::from(profile.fps) * seconds;
    let interval = Duration::from_secs(1) / profile.fps;
    let p50 = Duration::from_micros(measured.pacing.p50_us);
    let p95 = Duration::from_micros(measured.pacing.p95_us);
    let mean_bits = measured.bitrate_kbps * 1000.0 / f64::from(profile.fps);
    let nominal = at(
        mean_bits,
        PROBE_START_SHARE * f64::from(measured.probe_kbps),
    );
    let clip = interval.mul_f64(FRAME_PACING_SHARE);
    let before = at(mean_bits, PACING_GAIN * f64::from(MAX_KBPS)).min(clip);
    println!(
        "{}: encrypted → sent p50 {p50:?}, p95 {p95:?} ({} samples); probe {} kbit/s; \
         encoded {:.0} kbit/s (~{:.0} B per frame: nominal {nominal:?}, before {before:?}); \
         presented {} of {frames}",
        profile.name,
        measured.pacing.samples,
        measured.probe_kbps,
        measured.bitrate_kbps,
        mean_bits / 8.0,
        measured.presented
    );
    assert!(
        measured.probe_kbps > 0,
        "{}: the link probe measured nothing",
        profile.name
    );
    timing_assert!(
        measured.probe_kbps >= 2 * MAX_KBPS,
        "{}: the probe measured {} kbit/s, no headroom above the cap",
        profile.name,
        measured.probe_kbps
    );
    assert!(
        measured.pacing.samples as u64 >= frames / 2,
        "{}: only {} samples",
        profile.name,
        measured.pacing.samples
    );
    assert!(
        before >= clip.mul_f64(0.5),
        "{}: with ~{:.0} B per frame the previous rule did not even get near the share \
         ({before:?} of {clip:?})",
        profile.name,
        mean_bits / 8.0
    );
    if !latency {
        return;
    }
    timing_assert!(
        measured.probe_kbps >= 50_000,
        "{}: the probe measured {} kbit/s; the timing bound needs a local loop with headroom",
        profile.name,
        measured.probe_kbps
    );
    timing_assert!(
        p50 < nominal + TIMER_SLACK,
        "{}: p50 {p50:?} does not follow the measured rate (nominal {nominal:?} + {TIMER_SLACK:?})",
        profile.name
    );
    timing_assert!(
        p50 < before,
        "{}: p50 {p50:?} does not improve on the previous rule ({before:?})",
        profile.name
    );
}
