use std::sync::atomic::{AtomicU64, Ordering};

static ARRIVED: AtomicU64 = AtomicU64::new(0);
static EMPTY: AtomicU64 = AtomicU64::new(0);
static PACED_OUT: AtomicU64 = AtomicU64::new(0);
static REPEATED: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceCounters {
    pub arrived: u64,
    pub empty: u64,
    pub paced_out: u64,
    pub repeated: u64,
}

impl SourceCounters {
    pub fn since(self, before: Self) -> Self {
        Self {
            arrived: self.arrived.saturating_sub(before.arrived),
            empty: self.empty.saturating_sub(before.empty),
            paced_out: self.paced_out.saturating_sub(before.paced_out),
            repeated: self.repeated.saturating_sub(before.repeated),
        }
    }
}

pub fn source_counters() -> SourceCounters {
    SourceCounters {
        arrived: ARRIVED.load(Ordering::Relaxed),
        empty: EMPTY.load(Ordering::Relaxed),
        paced_out: PACED_OUT.load(Ordering::Relaxed),
        repeated: REPEATED.load(Ordering::Relaxed),
    }
}

#[allow(dead_code)]
pub(crate) fn record_arrived() {
    ARRIVED.fetch_add(1, Ordering::Relaxed);
}

#[allow(dead_code)]
pub(crate) fn record_empty() {
    EMPTY.fetch_add(1, Ordering::Relaxed);
}

#[allow(dead_code)]
pub(crate) fn record_paced_out() {
    PACED_OUT.fetch_add(1, Ordering::Relaxed);
}

#[allow(dead_code)]
pub(crate) fn record_repeated() {
    REPEATED.fetch_add(1, Ordering::Relaxed);
}
