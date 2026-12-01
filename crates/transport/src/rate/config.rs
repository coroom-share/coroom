#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateConfig {
    pub min_kbps: u32,
    pub max_kbps: u32,
    pub start_kbps: u32,
}

impl Default for RateConfig {
    fn default() -> Self {
        Self {
            min_kbps: 1_000,
            max_kbps: 50_000,
            start_kbps: 8_000,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RateInput<'a> {
    pub owd_us: &'a [i64],
    pub loss_fraction: f64,
    pub sent_objects: u64,
    pub ecn_ce: u32,
    pub received_bytes: u64,
    pub sent_bytes: u64,
}
