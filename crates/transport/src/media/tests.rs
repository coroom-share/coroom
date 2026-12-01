use std::time::Duration;

use super::interval_us;

#[test]
fn the_frame_interval_changes_while_running() {
    assert_eq!(interval_us(Duration::from_micros(16_667)), 16_667);
    assert_eq!(interval_us(Duration::ZERO), 1, "never zero");
    assert_eq!(interval_us(Duration::from_secs(1) / 15), 66_666);
}
