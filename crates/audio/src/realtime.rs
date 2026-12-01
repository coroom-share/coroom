pub const PRIORITY: u32 = 10;

pub fn promote_current_thread() -> Result<&'static str, String> {
    crate::platform::realtime::promote(PRIORITY)
}
