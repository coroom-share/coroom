use super::StatsWindow;
use crate::latency::{AudioCounters, AudioTrack, LatencyLedger};

impl StatsWindow {
    pub(crate) fn audio_line(&mut self, ledger: &LatencyLedger) -> Option<String> {
        let now = AudioTrack::ALL.map(|track| ledger.audio_counters(track));
        let before = std::mem::replace(&mut self.audio, now);
        let parts: Vec<String> = AudioTrack::ALL
            .into_iter()
            .zip(now.into_iter().zip(before))
            .filter_map(|(track, (now, mut before))| {
                if now.received < before.received {
                    before = AudioCounters::default();
                }
                let d = |f: fn(&AudioCounters) -> u64| f(&now).saturating_sub(f(&before));
                let received = d(|c| c.received);
                (received > 0).then(|| {
                    format!(
                        "{}: receives {received}, concealed {} (FEC {}, DRED {}), played from \
                         copies {}, late {}, empty {}, trimmed {}, stretched {}, longest gap {} \
                         frames, target {:.0} ms, jitter p95 {:.1} ms, output starved {} and \
                         overrun {}",
                        track.label(),
                        d(|c| c.concealed),
                        d(|c| c.recovered_fec),
                        d(|c| c.recovered_dred),
                        d(|c| c.recovered_redundant),
                        d(|c| c.late),
                        d(|c| c.underruns),
                        d(|c| c.trimmed),
                        d(|c| c.stretched),
                        now.max_gap_frames,
                        now.jitter_target_ms,
                        now.jitter_p95_ms,
                        d(|c| c.device_underruns),
                        d(|c| c.device_overruns),
                    )
                })
            })
            .collect();
        (!parts.is_empty()).then(|| format!("guest, audio: {}", parts.join("; ")))
    }
}
