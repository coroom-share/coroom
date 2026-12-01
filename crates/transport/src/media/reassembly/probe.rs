use std::time::Instant;

use coroom_proto::control::ControlMessage;
use coroom_proto::media::ObjectHeader;

use super::ReceiverCore;
use crate::media::probe::{MAX_OPEN_PROBES, ProbeOutcome};

#[derive(Debug)]
pub(super) struct ProbeState {
    count: u16,
    received: u16,
    bytes: u32,
    pub(super) first: Instant,
    last: Instant,
}

impl ReceiverCore {
    pub(super) fn probe_datagram(&mut self, header: &ObjectHeader, len: usize, now: Instant) {
        let count = header.object_count;
        let full = !self.probes.contains_key(&header.group) && self.probes.len() >= MAX_OPEN_PROBES;
        if count == 0 || header.object >= count || full {
            self.stats.invalid += 1;
            return;
        }
        let state = self.probes.entry(header.group).or_insert(ProbeState {
            count,
            received: 0,
            bytes: 0,
            first: now,
            last: now,
        });
        if state.count != count {
            self.stats.invalid += 1;
            return;
        }
        state.received = state.received.saturating_add(1);
        state.bytes = state.bytes.saturating_add(len as u32);
        state.last = now;
        if state.received >= count {
            self.report_probe(header.group);
        }
    }

    pub(super) fn report_probe(&mut self, train: u32) {
        let Some(state) = self.probes.remove(&train) else {
            return;
        };
        let outcome = ProbeOutcome {
            train,
            sent: state.count,
            received: state.received,
            bytes: state.bytes,
            span: state.last.saturating_duration_since(state.first),
        };
        self.outbox.push(ControlMessage::ProbeResult {
            train,
            sent: outcome.sent,
            received: outcome.received,
            bytes: outcome.bytes,
            span_us: u32::try_from(outcome.span.as_micros()).unwrap_or(u32::MAX),
        });
        self.last_probe = Some(outcome);
    }
}
