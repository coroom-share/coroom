use std::fmt;

use serde::Serialize;

use super::{AudioSummary, SpanStats, Stage, StageCopies, StageDrops, ms, percentiles};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LatencySummary {
    pub frames_in_window: usize,
    pub frames_captured: u64,
    pub frames_presented: u64,
    pub spans: Vec<SpanStats>,
    pub total: SpanStats,
    pub drops: Vec<StageDrops>,
    pub drops_total: u64,
    pub decode_errors: u64,
    pub fps: f64,
    pub bitrate_kbps: f64,
    pub fps_recent: f64,
    pub bitrate_recent_kbps: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video: Option<String>,
    pub cpu_copies: Vec<StageCopies>,
    pub cpu_copies_per_frame: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<InputLatency>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioSummary>,
}

impl LatencySummary {
    pub fn drop_ratio(&self) -> f64 {
        if self.frames_captured == 0 {
            0.0
        } else {
            self.drops_total as f64 / self.frames_captured as f64
        }
    }

    pub fn span_from(&self, from: Stage) -> Option<&SpanStats> {
        self.spans.iter().find(|span| span.from == from)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub struct InputLatency {
    pub samples: usize,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
    pub applied: u64,
    pub dropped: u64,
    pub queue_p50_us: u64,
    pub network_p50_us: u64,
    pub inject_p50_us: u64,
    pub repaired: u64,
}

impl InputLatency {
    pub fn from_samples(samples: Vec<u64>, applied: u64, dropped: u64) -> InputLatency {
        let p = percentiles(samples);
        InputLatency {
            samples: p.samples,
            p50_us: p.p50_us,
            p95_us: p.p95_us,
            p99_us: p.p99_us,
            max_us: p.max_us,
            applied,
            dropped,
            ..InputLatency::default()
        }
    }

    pub fn with_stages(
        mut self,
        queue_p50_us: u64,
        network_p50_us: u64,
        inject_p50_us: u64,
        repaired: u64,
    ) -> InputLatency {
        self.queue_p50_us = queue_p50_us;
        self.network_p50_us = network_p50_us;
        self.inject_p50_us = inject_p50_us;
        self.repaired = repaired;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LinkSummary {
    pub path: String,
    pub remote: Option<String>,
    pub rtt_ms: f64,
    pub target_kbps: u32,
    pub loss_percent: f64,
    pub groups_dropped: u64,
    pub groups_recovered: u64,
    pub epoch: u64,
    pub safety_number: String,
    pub peer_fingerprint: String,
    pub peer_name: String,
    pub sframe: bool,
}

impl fmt::Display for InputLatency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Input (capture → injected): p50 {:.2} ms · p95 {:.2} ms · p99 {:.2} ms · max {:.2} \
             ms ({} samples) · stage p50: queue {:.2} ms, network {:.2} ms, injection {:.2} ms · \
             {} events applied, {} dropped, {} gaps repaired",
            ms(self.p50_us),
            ms(self.p95_us),
            ms(self.p99_us),
            ms(self.max_us),
            self.samples,
            ms(self.queue_p50_us),
            ms(self.network_p50_us),
            ms(self.inject_p50_us),
            self.applied,
            self.dropped,
            self.repaired
        )
    }
}

impl fmt::Display for LinkSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Link with {}: {}{} · RTT {:.1} ms · target {} kbit/s · loss {:.1} % · {} groups \
             dropped, {} recovered",
            self.peer_name,
            self.path,
            self.remote
                .as_deref()
                .map_or_else(String::new, |remote| format!(" ({remote})")),
            self.rtt_ms,
            self.target_kbps,
            self.loss_percent,
            self.groups_dropped,
            self.groups_recovered
        )?;
        write!(
            f,
            "Encryption: {} · MLS epoch {} · safety number {}",
            if self.sframe {
                "SFrame"
            } else {
                "DISABLED (development)"
            },
            self.epoch,
            self.safety_number
        )
    }
}
