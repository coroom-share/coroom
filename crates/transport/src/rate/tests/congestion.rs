use std::sync::Arc;

use quinn::congestion::ControllerFactory;

use super::*;

#[test]
fn media_window_follows_the_contract() {
    assert_eq!(media_window(1_000, Duration::from_millis(1)), MIN_WINDOW);
    assert_eq!(media_window(8_000, Duration::from_millis(100)), 187_500);
    assert_eq!(media_window(80_000, Duration::from_millis(1)), 390_000);
    assert_eq!(
        controller_window(80_000, Duration::from_millis(1)),
        20_000_000
    );
    assert_eq!(controller_window(100, Duration::from_millis(1)), MIN_WINDOW);
}

#[test]
fn controller_counts_ecn_and_loss_events_separately() {
    let shared = CongestionShared::new(8_000);
    let factory = MediaControllerFactory::new(Arc::clone(&shared));
    let now = Instant::now();
    let mut controller = factory.build(now, 1200);
    controller.on_congestion_event(now, now, false, 0);
    controller.on_congestion_event(now, now, false, 1200);
    controller.on_congestion_event(now, now, false, 0);
    assert_eq!(shared.ecn_events(), 2);
    assert_eq!(shared.loss_events(), 1);
    let before = controller.window();
    shared.set_target_kbps(80_000);
    assert!(controller.window() > before);
}
