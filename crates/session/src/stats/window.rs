use std::time::Instant;

use super::{COUNTERS, Counters, STATS_PERIOD, sample_count, take_percentiles};
use crate::latency::{AudioCounters, AudioTrack, LatencyLedger, STAGES, Stage};

mod audio;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct LinkCounters {
    pub(crate) dropped: u64,
    pub(crate) late: u64,
    pub(crate) surplus: u64,
    pub(crate) lost_objects: u64,
    pub(crate) nacks: u64,
    pub(crate) keyframe_requests: u64,
}

#[derive(Debug)]
pub(crate) struct StatsWindow {
    at: Instant,
    counters: [u64; COUNTERS],
    drops: [u64; STAGES],
    link: LinkCounters,
    audio: [AudioCounters; 2],
    source: coroom_capture::SourceCounters,
}

impl StatsWindow {
    pub(crate) fn new(counters: &Counters, ledger: &LatencyLedger) -> Self {
        Self {
            at: Instant::now(),
            counters: counters.snapshot(),
            drops: drops(ledger),
            link: LinkCounters::default(),
            audio: AudioTrack::ALL.map(|track| ledger.audio_counters(track)),
            source: coroom_capture::source_counters(),
        }
    }

    pub(crate) fn due(&self) -> bool {
        self.at.elapsed() >= STATS_PERIOD
    }

    fn advance(
        &mut self,
        counters: &Counters,
        ledger: &LatencyLedger,
    ) -> (f64, [u64; COUNTERS], String) {
        let now = Instant::now();
        let seconds = now.duration_since(self.at).as_secs_f64().max(1e-3);
        let current = counters.snapshot();
        let delta = std::array::from_fn(|i| current[i].saturating_sub(self.counters[i]));
        let drops_now = drops(ledger);
        let dropped: Vec<String> = Stage::ALL
            .iter()
            .zip(drops_now.iter().zip(self.drops))
            .filter_map(|(stage, (now, before))| {
                let count = now.saturating_sub(before);
                (count > 0).then(|| format!("{}={count}", stage_id(*stage)))
            })
            .collect();
        self.at = now;
        self.counters = current;
        self.drops = drops_now;
        let dropped = if dropped.is_empty() {
            "0".to_owned()
        } else {
            dropped.join(",")
        };
        (seconds, delta, dropped)
    }

    pub(crate) fn host_line(
        &mut self,
        counters: &Counters,
        ledger: &LatencyLedger,
        target_kbps: u32,
    ) -> String {
        let (seconds, d, dropped) = self.advance(counters, ledger);
        let (p50, p95) = take_percentiles(&counters.encode_us);
        let scaled = sample_count(&counters.scale_us);
        let scale = if scaled == 0 {
            String::new()
        } else {
            let (p50, p95) = take_percentiles(&counters.scale_us);
            format!(" of which downscaled on CPU {scaled} ({p50:.1}/{p95:.1} ms p50/p95)")
        };
        let fps = |n: u64| n as f64 / seconds;
        let now = coroom_capture::source_counters();
        let source = now.since(std::mem::replace(&mut self.source, now));
        format!(
            "host: capture {:.1} fps (source gives {:.1}: off cadence {:.1}, cursor only {:.1}, \
             repeated {:.1}), encode {:.1} fps ({p50:.1}/{p95:.1} ms p50/p95){scale}, send {:.1} \
             fps, target {target_kbps} kbit/s, actual {:.0} kbit/s, forced intra {} (coalesced \
             {}), bitrate changes {}, unsent on stalled link {}, drops {dropped}",
            fps(d[0]),
            fps(source.arrived),
            fps(source.paced_out),
            fps(source.empty),
            fps(source.repeated),
            fps(d[1]),
            fps(d[3]),
            d[2] as f64 * 8.0 / 1000.0 / seconds,
            d[8],
            d[9],
            d[11],
            d[13],
        )
    }

    pub(crate) fn guest_line(
        &mut self,
        counters: &Counters,
        ledger: &LatencyLedger,
        link: LinkCounters,
    ) -> String {
        let (seconds, d, dropped) = self.advance(counters, ledger);
        let (p50, p95) = take_percentiles(&counters.decode_us);
        let fps = |n: u64| n as f64 / seconds;
        let mut before = std::mem::replace(&mut self.link, link);
        if link.dropped < before.dropped || link.nacks < before.nacks {
            before = LinkCounters::default();
        }
        format!(
            "guest: receive {:.1} fps ({:.0} kbit/s), decode {:.1} fps ({p50:.1}/{p95:.1} ms \
             p50/p95), present {:.1} fps, groups lost {}, objects lost {}, late {} and surplus {}, \
             nack {}, \
             intra requested {} (+{} from the receiver), decoder changes {}, drops {dropped}",
            fps(d[4]),
            d[5] as f64 * 8.0 / 1000.0 / seconds,
            fps(d[6]),
            fps(d[7]),
            link.dropped.saturating_sub(before.dropped),
            link.lost_objects.saturating_sub(before.lost_objects),
            link.late.saturating_sub(before.late),
            link.surplus.saturating_sub(before.surplus),
            link.nacks.saturating_sub(before.nacks),
            d[10],
            link.keyframe_requests
                .saturating_sub(before.keyframe_requests),
            d[12],
        )
    }
}

fn drops(ledger: &LatencyLedger) -> [u64; STAGES] {
    let mut out = [0; STAGES];
    for drop in ledger.summary().drops {
        out[drop.stage.index()] = drop.count;
    }
    out
}

fn stage_id(stage: Stage) -> &'static str {
    match stage {
        Stage::Captured => "capture",
        Stage::Encoded => "enc",
        Stage::Encrypted => "encr",
        Stage::Sent => "send",
        Stage::Received => "recv",
        Stage::Decrypted => "decr",
        Stage::Decoded => "dec",
        Stage::Presented => "pres",
    }
}
