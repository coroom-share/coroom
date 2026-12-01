use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRef<'a> {
    pub seq: u32,
    pub capture_us: u32,
    pub flags: u8,
    pub frames: u8,
    pub arrived: Instant,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lost<'a> {
    pub seq: u32,
    pub capture_us: Option<u32>,
    pub next: Option<(&'a [u8], u8)>,
    pub stretch: bool,
    pub frames: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pop<'a> {
    Frame(FrameRef<'a>),
    Plc(Lost<'a>),
    Wait,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct JitterStats {
    pub received: u64,
    pub played: u64,
    pub concealed: u64,
    pub recovered_fec: u64,
    pub recovered_dred: u64,
    pub recovered_redundant: u64,
    pub late: u64,
    pub duplicates: u64,
    pub underruns: u64,
    pub trimmed: u64,
    pub stretched: u64,
    pub max_gap_frames: u32,
    pub target_ms: f64,
    pub jitter_p95_ms: f64,
    pub jitter_p99_ms: f64,
    pub level_frames: f64,
    pub lead_ms: f64,
}
