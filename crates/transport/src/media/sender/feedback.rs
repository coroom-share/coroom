use std::time::Instant;

use coroom_proto::control::Feedback;

use super::MediaSender;
use crate::media::DEFAULT_SOURCE;
use crate::media::repair::repair_ratio_for_loss;
use crate::rate::RateInput;

impl MediaSender {
    pub fn on_feedback(&self, feedback: &Feedback) -> u32 {
        self.on_feedback_from(DEFAULT_SOURCE, feedback)
    }

    pub fn on_feedback_from(&self, source: u64, feedback: &Feedback) -> u32 {
        let now = Instant::now();
        let ecn_events = self.conn.congestion().ecn_events();
        let start_kbps = self.start_kbps();
        let Ok(mut state) = self.state.lock() else {
            return start_kbps;
        };
        let state = &mut *state;
        let owd: Vec<i64> = feedback
            .owd_samples
            .iter()
            .filter_map(|(group, arrival)| {
                let sent = state.history.iter().find(|sent| sent.group == *group)?;
                Some(i64::from(
                    (*arrival as u32).wrapping_sub(sent.sent_us as u32) as i32,
                ))
            })
            .collect();
        let covered = state
            .cumulative
            .iter()
            .rev()
            .find(|(group, _, _)| *group <= feedback.highest_group)
            .map(|(_, objects, bytes)| (*objects, *bytes));

        let entry = state.source_mut(source, self.rate_config());
        if let Some(last) = &entry.last_feedback
            && (last == feedback
                || feedback.received_bytes < last.received_bytes
                || feedback.highest_group < last.highest_group)
        {
            return state.target_or(start_kbps);
        }
        entry.last_feedback = Some(feedback.clone());
        let (sources, sent_bytes_total) =
            covered.unwrap_or((entry.last_sources, entry.last_sent_bytes));
        let lost = feedback.lost_objects.saturating_sub(entry.last_lost);
        let sent = sources.saturating_sub(entry.last_sources);
        let sent_bytes = sent_bytes_total.saturating_sub(entry.last_sent_bytes);
        let received_bytes = feedback.received_bytes.saturating_sub(entry.last_received);
        let loss_fraction = if sent > 0 {
            (f64::from(lost) / sent as f64).min(1.0)
        } else {
            0.0
        };
        if sent > 0 {
            entry.last_sources = sources;
            entry.last_lost = feedback.lost_objects;
            entry.last_sent_bytes = sent_bytes_total;
        }
        entry.last_received = feedback.received_bytes;
        let ecn_ce = (ecn_events.saturating_sub(entry.last_ecn)
            + u64::from(feedback.ecn_ce.saturating_sub(entry.last_feedback_ecn)))
        .min(u64::from(u32::MAX)) as u32;
        entry.last_ecn = ecn_events;
        entry.last_feedback_ecn = feedback.ecn_ce;

        entry.rate.update(
            now,
            RateInput {
                owd_us: &owd,
                loss_fraction,
                sent_objects: sent,
                ecn_ce,
                received_bytes,
                sent_bytes,
            },
        );
        entry.repair_ratio = repair_ratio_for_loss(entry.rate.loss().max(loss_fraction * 0.5));
        state.refresh_repair_ratio();
        let target = state.target_or(start_kbps);
        self.conn.set_target_kbps(target);
        target
    }

    pub fn forget_source(&self, source: u64) {
        let start_kbps = self.start_kbps();
        if let Ok(mut state) = self.state.lock() {
            state.sources.retain(|s| s.id != source);
            state.refresh_repair_ratio();
            self.conn.set_target_kbps(state.target_or(start_kbps));
        }
    }
}
