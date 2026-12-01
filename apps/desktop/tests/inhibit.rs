use std::time::Duration;

use coroom_desktop::inhibit::IdleInhibitor;

#[test]
fn dropping_the_inhibitor_never_waits_for_the_portal() {
    let started = std::time::Instant::now();
    drop(IdleInhibitor::start("coroom test"));
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
#[ignore = "needs the desktop portal"]
fn the_desktop_accepts_the_inhibition() {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let inhibitor = IdleInhibitor::start("coroom test");
    std::thread::sleep(Duration::from_secs(
        std::env::var("INHIBIT_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(6),
    ));
    drop(inhibitor);
}
