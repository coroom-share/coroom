use std::time::Instant;

use coroom_transport::loopback::{UdpReceiver, UdpSender};
use crossbeam_channel::{Receiver, Sender};

use super::{POLL, PipelineError, Shared, recv_or_stop, send_latest};
use crate::latency::{LatencyLedger, Stage};
use crate::stats::bump;

#[derive(Debug)]
pub(crate) struct Compressed {
    pub(crate) frame_id: u64,
    pub(crate) keyframe: bool,
    pub(crate) data: Vec<u8>,
}

pub fn extend_frame_id(last: Option<u64>, low: u32) -> u64 {
    let Some(last) = last else {
        return u64::from(low);
    };
    let base = (last & !0xFFFF_FFFF) | u64::from(low);
    let span = 1u64 << 32;
    [base.checked_sub(span), Some(base), base.checked_add(span)]
        .into_iter()
        .flatten()
        .min_by_key(|candidate| candidate.abs_diff(last))
        .unwrap_or(base)
}

pub(super) fn send_loop(
    sender: UdpSender,
    rx: Receiver<Compressed>,
    shared: &Shared,
    ledger: &LatencyLedger,
) -> Result<(), PipelineError> {
    while let Some(frame) = recv_or_stop(&rx, shared) {
        let wire_id = frame.frame_id as u32;
        sender
            .send_frame(wire_id, frame.keyframe, &frame.data)
            .map_err(|err| PipelineError::Transport(err.to_string()))?;
        ledger.mark(frame.frame_id, Stage::Sent, Instant::now());
        bump(&shared.counters.sent);
    }
    Ok(())
}

pub(super) fn recv_loop(
    mut receiver: UdpReceiver,
    tx: Sender<Compressed>,
    evict: Receiver<Compressed>,
    shared: &Shared,
    ledger: &LatencyLedger,
) -> Result<(), PipelineError> {
    let mut last_id = None;
    let mut dropped = 0;
    while !shared.stopping() {
        let frame = receiver
            .recv_frame(POLL)
            .map_err(|err| PipelineError::Transport(err.to_string()))?;
        let now = Instant::now();
        let lost = receiver.dropped() - dropped;
        if lost > 0 {
            dropped = receiver.dropped();
            for _ in 0..lost {
                ledger.record_drop(Stage::Received);
            }
            shared.request_keyframe();
        }
        let Some(frame) = frame else {
            continue;
        };
        let frame_id = extend_frame_id(last_id, frame.frame_id);
        last_id = Some(frame_id);
        ledger.mark(frame_id, Stage::Received, now);
        ledger.mark(frame_id, Stage::Decrypted, now);
        let compressed = Compressed {
            frame_id,
            keyframe: frame.keyframe,
            data: frame.data,
        };
        match send_latest(&tx, &evict, compressed, ledger, Stage::Decoded) {
            Ok(true) => shared.request_keyframe(),
            Ok(false) => {}
            Err(()) => break,
        }
    }
    Ok(())
}
