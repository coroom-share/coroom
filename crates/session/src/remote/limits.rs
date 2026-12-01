use std::time::Duration;

pub const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
pub const GUEST_FRAME_INTERVAL: Duration = Duration::from_micros(16_667);
pub const RATE_PERIOD: Duration = Duration::from_millis(100);
pub const CAPABILITIES_TIMEOUT: Duration = Duration::from_secs(3);
pub const CURSOR_PERIOD: Duration = Duration::from_millis(8);
pub const QUALITY_PROBE: Duration = Duration::from_secs(1);
pub const MEDIA_WATCHDOG: Duration = Duration::from_secs(3);
pub const CURSOR_DATAGRAM_FRESH: Duration = Duration::from_millis(400);
pub const CURSOR_STREAM_PERIOD: Duration = Duration::from_millis(100);
pub const QUALITY_PING_PERIOD: Duration = Duration::from_millis(100);
pub const MAX_RECONNECT_ATTEMPTS: u32 = 5;
pub const RECONNECT_BASE_DELAY: Duration = Duration::from_millis(500);
pub const UNLIMITED_KBPS: u32 = 500_000;
pub const SOURCE_START_DEADLINE: Duration = Duration::from_secs(10);

pub fn start_kbps(max_kbps: u32) -> u32 {
    max_kbps.clamp(1, 8_000)
}

pub fn min_kbps(max_kbps: u32) -> u32 {
    (max_kbps / 10).clamp(100, 500).min(max_kbps.max(1))
}

pub fn reconnect_delay(attempt: u32) -> Duration {
    RECONNECT_BASE_DELAY * 2u32.saturating_pow(attempt.saturating_sub(1).min(10))
}
