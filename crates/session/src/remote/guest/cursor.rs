use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_capture::CursorState;
use coroom_transport::PeerConnection;
use coroom_transport::proto::control::{ControlMessage, parse_control_datagram_tagged};

use super::super::{CURSOR_DATAGRAM_FRESH, Core};

pub(super) async fn control_datagrams(core: Arc<Core>, connection: PeerConnection) {
    while let Ok(datagram) = connection.read_control_datagram().await {
        let Ok((
            seq,
            ControlMessage::Cursor {
                x,
                y,
                visible,
                shape_id,
            },
        )) = parse_control_datagram_tagged(&datagram)
        else {
            continue;
        };
        let now = Instant::now();
        let last = core.cursor_seq.load(Ordering::Acquire);
        if cursor_datagrams_fresh(&core, now) && seq.wrapping_sub(last) as i32 <= 0 {
            continue;
        }
        core.cursor_seq.store(seq, Ordering::Release);
        core.cursor_datagram_us
            .store(core.clock_us(now).max(1), Ordering::Release);
        core.shared.set_cursor(CursorState {
            x,
            y,
            visible,
            shape_id,
        });
    }
}

pub(super) fn cursor_datagrams_fresh(core: &Core, now: Instant) -> bool {
    let at = core.cursor_datagram_us.load(Ordering::Acquire);
    at != 0 && core.clock_us(now).saturating_sub(at) < CURSOR_DATAGRAM_FRESH.as_micros() as u64
}
