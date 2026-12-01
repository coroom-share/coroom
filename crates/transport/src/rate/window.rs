use std::time::Duration;

pub const MIN_WINDOW: u64 = 64 * 1024;

pub const WINDOW_RTT_FACTOR: f64 = 1.5;

pub const OUTAGE_ALLOWANCE: Duration = Duration::from_secs(2);

pub const ACK_DELAY_ALLOWANCE: Duration = Duration::from_millis(25);

pub fn controller_window(target_kbps: u32, rtt: Duration) -> u64 {
    let outage = (u64::from(target_kbps) * 1000 / 8) as f64 * OUTAGE_ALLOWANCE.as_secs_f64();
    media_window(target_kbps, rtt).max(outage as u64)
}

pub fn media_window(target_kbps: u32, rtt: Duration) -> u64 {
    let bytes_per_second = u64::from(target_kbps) * 1000 / 8;
    let bdp = bytes_per_second as f64 * (rtt + ACK_DELAY_ALLOWANCE).as_secs_f64();
    ((bdp * WINDOW_RTT_FACTOR) as u64).max(MIN_WINDOW)
}
