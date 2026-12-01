use std::time::{Duration, Instant};

use serde::Serialize;

use super::percentiles;

pub const STAGES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub enum Stage {
    Captured,
    Encoded,
    Encrypted,
    Sent,
    Received,
    Decrypted,
    Decoded,
    Presented,
}

impl Stage {
    pub const ALL: [Stage; STAGES] = [
        Stage::Captured,
        Stage::Encoded,
        Stage::Encrypted,
        Stage::Sent,
        Stage::Received,
        Stage::Decrypted,
        Stage::Decoded,
        Stage::Presented,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn label(self) -> &'static str {
        match self {
            Stage::Captured => "capture",
            Stage::Encoded => "encoded",
            Stage::Encrypted => "encrypted",
            Stage::Sent => "sent",
            Stage::Received => "received",
            Stage::Decrypted => "decrypted",
            Stage::Decoded => "decoded",
            Stage::Presented => "presented",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameTimeline {
    pub frame_id: u64,
    pub marks: [Option<Instant>; STAGES],
}

impl FrameTimeline {
    pub fn at(&self, stage: Stage) -> Option<Instant> {
        self.marks[stage.index()]
    }

    pub fn is_complete(&self) -> bool {
        self.marks.iter().all(Option::is_some)
    }

    pub fn span(&self, from: Stage, to: Stage) -> Option<Duration> {
        let (from, to) = (self.at(from)?, self.at(to)?);
        Some(to.saturating_duration_since(from))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SpanStats {
    pub from: Stage,
    pub to: Stage,
    pub samples: usize,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
}

impl SpanStats {
    pub(super) fn new(from: Stage, to: Stage, samples: Vec<u64>) -> Self {
        let p = percentiles(samples);
        SpanStats {
            from,
            to,
            samples: p.samples,
            p50_us: p.p50_us,
            p95_us: p.p95_us,
            p99_us: p.p99_us,
            max_us: p.max_us,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StageDrops {
    pub stage: Stage,
    pub count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct StageCopies {
    pub stage: Stage,
    pub frames: u64,
    pub total: u64,
    pub per_frame: f64,
}
