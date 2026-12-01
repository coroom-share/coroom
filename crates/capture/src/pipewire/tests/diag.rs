use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use pipewire::spa;

use crate::pipewire::diag::{StreamDiag, data_type_name};
use crate::pipewire::pixels::instant_from_monotonic;

#[test]
fn stream_diagnostics_explain_an_empty_start() {
    let diag = StreamDiag::default();
    assert!(diag.summary().contains("did not connect the node"));
    assert!(!diag.streaming.load(Ordering::Relaxed));
    diag.set_state("Paused");
    diag.set_format("BGRx 1920×1080, shared memory".to_owned());
    diag.buffers.store(6, Ordering::Relaxed);
    let summary = diag.summary();
    assert!(summary.contains("Paused") && summary.contains("1920×1080"));
    assert!(summary.contains("buffers added: 6"));
    assert_eq!(data_type_name(spa::sys::SPA_DATA_DmaBuf), "DmaBuf");
    let now = Instant::now();
    let ts = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    let mono = Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32);
    let dated = instant_from_monotonic(mono - Duration::from_millis(2), now).unwrap();
    let age = now.duration_since(dated);
    assert!(age >= Duration::from_millis(2), "{age:?}");
    coroom_testkit::timing_assert!(
        age < Duration::from_millis(500),
        "the 2 ms old timestamp comes out as {age:?}: the thread stalled between both clock reads"
    );
    assert!(instant_from_monotonic(mono + Duration::from_secs(5), now).is_none());
    assert!(instant_from_monotonic(mono - Duration::from_secs(5), now).is_none());
}
