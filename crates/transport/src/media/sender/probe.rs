use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use bytes::Bytes;
use coroom_proto::media::{ObjectHeader, Track};
use tracing::debug;

use super::MediaSender;
use crate::TransportError;
use crate::media::datagram;
use crate::media::probe::{
    PROBE_MAX_PACE_KBPS, PROBE_PACES_REMEMBERED, PROBE_PACKETS, ProbeOutcome, span_for,
};
use crate::media::timer::send_paced;
use crate::rate::PROBE_START_SHARE;

impl MediaSender {
    pub fn probe_due(&self) -> Option<u32> {
        let mut state = self.state.lock().ok()?;
        let now = Instant::now();
        state
            .sources
            .iter_mut()
            .filter_map(|source| source.rate.probe_due(now))
            .max()
    }

    pub async fn send_probe(&self, pace_kbps: u32) -> Result<u32, TransportError> {
        self.send_probe_train(pace_kbps, PROBE_PACKETS).await
    }

    pub async fn send_probe_train(
        &self,
        pace_kbps: u32,
        count: u16,
    ) -> Result<u32, TransportError> {
        let count = count.max(2);
        let train = self.next_train.fetch_add(1, Ordering::Relaxed);
        let payload = vec![0u8; self.symbol_size()?];
        let packets: Vec<Bytes> = (0..count)
            .map(|index| {
                let header = ObjectHeader {
                    track: Track::Probe,
                    flags: if index + 1 == count {
                        ObjectHeader::LAST_OBJECT
                    } else {
                        0
                    },
                    group: train,
                    object: index,
                    object_count: count,
                    payload_len: payload.len() as u16,
                    epoch_hint: 0,
                };
                datagram(header, &payload)
            })
            .collect();
        let bytes: usize = packets.iter().map(Bytes::len).sum();
        let pace_kbps = pace_kbps.clamp(1, PROBE_MAX_PACE_KBPS);
        if let Ok(mut state) = self.state.lock() {
            state.probe_paces.push_back((train, pace_kbps));
            while state.probe_paces.len() > PROBE_PACES_REMEMBERED {
                state.probe_paces.pop_front();
            }
        }
        let pacing = Duration::from_secs_f64(bytes as f64 * 8.0 / (f64::from(pace_kbps) * 1000.0));
        send_paced(&self.conn, packets, pacing, train, &self.timer_lag).await?;
        Ok(train)
    }

    pub fn on_probe_result(&self, source: u64, outcome: ProbeOutcome) -> Option<u32> {
        let mut state = self.state.lock().ok()?;
        let pace = state
            .probe_paces
            .iter()
            .find(|(train, _)| *train == outcome.train)
            .map(|(_, pace)| *pace);
        let Some(kbps) = outcome.checked_kbps(pace) else {
            debug!(
                train = outcome.train,
                raw_kbps = outcome.kbps(),
                pace_kbps = pace,
                "probe train discarded: it measured far above its send pace"
            );
            return None;
        };
        let outcome = ProbeOutcome {
            span: span_for(outcome, kbps),
            ..outcome
        };
        let entry = state.source_mut(source, self.rate_config());
        let best = entry.probe.and_then(|probe| probe.kbps()).unwrap_or(0);
        if kbps > best {
            entry.probe = Some(outcome);
            if entry.last_sources == 0 {
                entry
                    .rate
                    .restart((f64::from(kbps) * PROBE_START_SHARE).round() as u32);
            }
        }
        entry.rate.on_probe(
            Instant::now(),
            pace.unwrap_or(kbps),
            Some(kbps),
            outcome.lost(),
            outcome.sent,
        );
        self.conn
            .set_target_kbps(state.target_or(self.start_kbps()));
        Some(kbps)
    }

    pub fn probe(&self, source: u64) -> Option<ProbeOutcome> {
        self.state.lock().ok()?.source(source)?.probe
    }
}
