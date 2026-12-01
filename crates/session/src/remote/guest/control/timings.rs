use std::collections::VecDeque;

use coroom_transport::media::MediaReceiver;

use super::super::super::Core;
use super::super::MAX_PENDING_TIMINGS;
use crate::latency::Stage;
use crate::loopback::extend_frame_id;

const STAGES: [Stage; 4] = [
    Stage::Captured,
    Stage::Encoded,
    Stage::Encrypted,
    Stage::Sent,
];

#[derive(Default)]
pub(super) struct Timings {
    last_id: Option<u64>,
    pending: VecDeque<(u64, [u64; 4])>,
}

impl Timings {
    pub(super) fn push(&mut self, group: u32, marks: [u64; 4]) {
        let frame_id = extend_frame_id(self.last_id, group);
        self.last_id = Some(frame_id);
        self.pending.push_back((frame_id, marks));
        while self.pending.len() > MAX_PENDING_TIMINGS {
            self.pending.pop_front();
        }
    }

    pub(super) fn flush(&mut self, receiver: &MediaReceiver, core: &Core) {
        if receiver.clock_offset_us().is_none() {
            return;
        }
        while let Some((frame_id, marks)) = self.pending.pop_front() {
            for (stage, us) in STAGES.iter().zip(marks) {
                if let Some(at) = receiver.remote_instant(us) {
                    core.ledger.mark(frame_id, *stage, at);
                }
            }
        }
    }
}
