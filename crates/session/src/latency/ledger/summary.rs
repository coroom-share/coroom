use std::time::Instant;

use super::LatencyLedger;
use crate::latency::{
    InputLatency, LatencySummary, STAGES, SpanStats, Stage, StageCopies, StageDrops, duration_us,
    nearest_rank, rate,
};

struct Snapshot {
    frames: Vec<[Option<Instant>; STAGES]>,
    marks_total: [u64; STAGES],
    drops: [u64; STAGES],
    copies: [(u64, u64); STAGES],
    decode_errors: u64,
    video: Option<String>,
    bitrate_kbps: f64,
    bitrate_recent_kbps: f64,
    input: Vec<u64>,
    input_stages: [Vec<u64>; 3],
    input_counts: (u64, u64),
    input_report: Option<InputLatency>,
}

impl Snapshot {
    fn span(&self, from: Stage, to: Stage) -> SpanStats {
        let samples = self
            .frames
            .iter()
            .filter_map(|marks| {
                let (a, b) = (marks[from.index()]?, marks[to.index()]?);
                Some(duration_us(b.saturating_duration_since(a)))
            })
            .collect();
        SpanStats::new(from, to, samples)
    }

    fn input(&self) -> Option<InputLatency> {
        let (applied, dropped) = self.input_counts;
        if self.input.is_empty() && applied + dropped == 0 {
            return None;
        }
        let p50 = |stage: &[u64]| {
            let mut sorted = stage.to_vec();
            sorted.sort_unstable();
            nearest_rank(&sorted, 50.0)
        };
        let [queue, network, inject] = &self.input_stages;
        Some(
            InputLatency::from_samples(self.input.clone(), applied, dropped).with_stages(
                p50(queue),
                p50(network),
                p50(inject),
                0,
            ),
        )
    }
}

impl LatencyLedger {
    fn snapshot(&self, is_recent: impl Fn(Instant) -> bool) -> Snapshot {
        let inner = self.lock();
        let recent_bytes: u64 = inner
            .encoded
            .iter()
            .filter(|&&(at, _)| is_recent(at))
            .map(|&(_, bytes)| bytes)
            .sum();
        Snapshot {
            bitrate_recent_kbps: recent_bytes as f64 * 8.0 / Self::RECENT.as_secs_f64() / 1000.0,
            frames: inner.frames.values().copied().collect(),
            marks_total: inner.marks_total,
            drops: inner.drops,
            copies: inner.copies,
            decode_errors: inner.decode_errors,
            video: inner.video.clone(),
            bitrate_kbps: match (inner.encoded.front(), inner.encoded.back()) {
                (Some(&(first, _)), Some(&(last, _))) if last > first => {
                    let bytes: u64 = inner.encoded.iter().skip(1).map(|&(_, n)| n).sum();
                    bytes as f64 * 8.0 / (last - first).as_secs_f64() / 1000.0
                }
                _ => 0.0,
            },
            input: inner.input.iter().copied().collect(),
            input_stages: std::array::from_fn(|i| inner.input_stages[i].iter().copied().collect()),
            input_counts: inner.input_counts,
            input_report: inner.input_report,
        }
    }

    pub fn summary(&self) -> LatencySummary {
        let recent_from = Instant::now().checked_sub(Self::RECENT);
        let is_recent = |at: Instant| recent_from.is_none_or(|from| at > from);
        let snap = self.snapshot(is_recent);
        let mut presented: Vec<Instant> = snap
            .frames
            .iter()
            .filter_map(|marks| marks[Stage::Presented.index()])
            .collect();
        presented.sort_unstable();
        let drops: Vec<StageDrops> = Stage::ALL
            .map(|stage| StageDrops {
                stage,
                count: snap.drops[stage.index()],
            })
            .into();
        let cpu_copies: Vec<StageCopies> = Stage::ALL
            .into_iter()
            .filter_map(|stage| {
                let (frames, total) = snap.copies[stage.index()];
                (frames > 0).then(|| StageCopies {
                    stage,
                    frames,
                    total,
                    per_frame: total as f64 / frames as f64,
                })
            })
            .collect();
        LatencySummary {
            frames_in_window: snap.frames.len(),
            frames_captured: snap.marks_total[Stage::Captured.index()],
            frames_presented: snap.marks_total[Stage::Presented.index()],
            spans: Stage::ALL
                .windows(2)
                .map(|pair| snap.span(pair[0], pair[1]))
                .collect(),
            total: snap.span(Stage::Captured, Stage::Presented),
            drops_total: drops.iter().map(|drop| drop.count).sum(),
            decode_errors: snap.decode_errors,
            drops,
            fps: rate(presented.len().saturating_sub(1) as u64, &presented),
            bitrate_kbps: snap.bitrate_kbps,
            fps_recent: presented.iter().filter(|&&at| is_recent(at)).count() as f64
                / Self::RECENT.as_secs_f64(),
            bitrate_recent_kbps: snap.bitrate_recent_kbps,
            cpu_copies_per_frame: cpu_copies.iter().map(|copies| copies.per_frame).sum(),
            cpu_copies,
            input: snap.input_report.or_else(|| snap.input()),
            video: snap.video,
            link: None,
            audio: self.audio_summary(),
        }
    }
}
