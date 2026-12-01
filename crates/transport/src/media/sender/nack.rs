use std::sync::Arc;
use std::time::Instant;

use bytes::Bytes;
use coroom_proto::media::Track;
use tracing::debug;

use super::MediaSender;
use crate::media::pacing::{NACK_BURST, pacing_duration};
use crate::media::timer::send_paced;

impl MediaSender {
    pub fn on_nack(&self, track: Track, group: u32, missing: &[u16]) -> usize {
        let packets = self.nacked_packets(track, group, missing);
        if packets.len() > NACK_BURST
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            let bytes = packets.iter().map(Bytes::len).sum();
            let (pace_kbps, headroom, capped) = self.pacing_plan_capped();
            let pacing = pacing_duration(
                bytes,
                pace_kbps,
                self.frame_interval(),
                true,
                headroom,
                capped,
                &self.config.pacing,
            );
            let conn = self.conn.clone();
            let lag = Arc::clone(&self.timer_lag);
            let count = packets.len();
            runtime.spawn(async move {
                if let Err(err) = send_paced(&conn, packets, pacing, group, &lag).await {
                    debug!(error = %err, group, "could not resend what a Nack asked for");
                }
            });
            return count;
        }
        packets
            .into_iter()
            .filter_map(|packet| self.conn.send_datagram(packet).ok())
            .count()
    }

    fn nacked_packets(&self, track: Track, group: u32, missing: &[u16]) -> Vec<Bytes> {
        let now = Instant::now();
        let window = self.conn.rtt() / 2;
        let Ok(mut state) = self.state.lock() else {
            return Vec::new();
        };
        let Some(sent) = state
            .history
            .iter_mut()
            .find(|sent| sent.track == track && sent.group == group)
        else {
            return Vec::new();
        };
        let duplicate = sent.last_nack.as_ref().is_some_and(|(at, previous)| {
            previous == missing && now.saturating_duration_since(*at) < window
        });
        if duplicate {
            return Vec::new();
        }
        sent.last_nack = Some((now, missing.to_vec()));
        if missing.is_empty() {
            return sent.sources.clone();
        }
        missing
            .iter()
            .filter_map(|index| sent.sources.get(usize::from(*index)).cloned())
            .collect()
    }
}
