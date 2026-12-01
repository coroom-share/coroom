use std::collections::VecDeque;
use std::time::Instant;

use coroom_transport::proto::control::PadState as HostPad;
use coroom_transport::proto::input::InputState;

use super::LATENCY_WINDOW;
use super::pad::PadState;
use crate::Permissions;

#[derive(Default)]
pub(super) struct Samples(pub(super) VecDeque<u64>);

impl Samples {
    pub(super) fn push(&mut self, us: u64) {
        self.0.push_back(us);
        while self.0.len() > LATENCY_WINDOW {
            self.0.pop_front();
        }
    }

    pub(super) fn p50(&self) -> u64 {
        if self.0.is_empty() {
            return 0;
        }
        let mut values: Vec<u64> = self.0.iter().copied().collect();
        let middle = values.len() / 2;
        *values.select_nth_unstable(middle).1
    }
}

pub(super) type PadTold = (u8, HostPad, Option<String>);

#[derive(Default)]
pub(super) struct GuestState {
    pub(super) permissions: Permissions,
    pub(super) pad: Option<PadState>,
    pub(super) pad_problem: Option<String>,
    pub(super) told: Option<PadTold>,
    pub(super) last_seq: Option<u32>,
    pub(super) edges: EdgeOrder,
    pub(super) view: InputState,
    pub(super) applied: u64,
    pub(super) dropped: u64,
    pub(super) repaired: u64,
    pub(super) latencies: Samples,
    pub(super) queue: Samples,
    pub(super) network: Samples,
    pub(super) inject: Samples,
    pub(super) dirty: bool,
    pub(super) stats_changed: bool,
    pub(super) last_packet: Option<Instant>,
    pub(super) stale: bool,
    pub(super) video_paused: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PacketTiming {
    pub(super) seq: u32,
    pub(super) received: Instant,
    pub(super) queued_us: u16,
    pub(super) network_us: Option<u64>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct EdgeOrder {
    pub(super) next: Option<u16>,
}

impl EdgeOrder {
    pub(super) fn accept(&mut self, first: u16, count: usize) -> (usize, u16) {
        if count == 0 {
            return (0, 0);
        }
        let after = first.wrapping_add(count as u16);
        let Some(next) = self.next else {
            self.next = Some(after);
            return (0, 0);
        };
        let ahead = first.wrapping_sub(next) as i16;
        if ahead > 0 {
            self.next = Some(after);
            return (0, ahead as u16);
        }
        let done = usize::from(ahead.unsigned_abs()).min(count);
        if done < count {
            self.next = Some(after);
        }
        (done, 0)
    }
}
