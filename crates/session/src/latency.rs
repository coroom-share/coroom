use std::time::{Duration, Instant};

mod audio;
mod display;
mod ledger;
mod stage;
mod summary;

pub use audio::{
    AUDIO_STAGES, AudioCounters, AudioSide, AudioSpan, AudioStage, AudioSummary, AudioTimeline,
    AudioTrack, AudioTrackSummary, AvSummary,
};
pub use ledger::LatencyLedger;
pub use stage::{FrameTimeline, STAGES, SpanStats, Stage, StageCopies, StageDrops};
pub use summary::{InputLatency, LatencySummary, LinkSummary};

pub fn nearest_rank(sorted: &[u64], percentile: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (percentile / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

struct Percentiles {
    samples: usize,
    p50_us: u64,
    p95_us: u64,
    p99_us: u64,
    max_us: u64,
}

fn percentiles(mut samples: Vec<u64>) -> Percentiles {
    samples.sort_unstable();
    Percentiles {
        samples: samples.len(),
        p50_us: nearest_rank(&samples, 50.0),
        p95_us: nearest_rank(&samples, 95.0),
        p99_us: nearest_rank(&samples, 99.0),
        max_us: samples.last().copied().unwrap_or(0),
    }
}

fn ms(us: u64) -> f64 {
    us as f64 / 1000.0
}

fn duration_us(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

fn rate(events: u64, sorted: &[Instant]) -> f64 {
    match (sorted.first(), sorted.last()) {
        (Some(&first), Some(&last)) if last > first => events as f64 / (last - first).as_secs_f64(),
        _ => 0.0,
    }
}
