use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use bytes::Bytes;
use coroom_capture::CursorState;
use coroom_transport::proto::control::{ControlMessage, control_datagram_tagged};

use super::ctx::HostCtx;
use crate::GuestId;
use crate::remote::negotiate::shape_to_message;
use crate::remote::{CURSOR_PERIOD, CURSOR_STREAM_PERIOD, lock};

#[derive(Debug, Default)]
struct CursorSent {
    cursor: Option<CursorState>,
    shape: Option<u64>,
    stream_at: Option<Instant>,
}

fn cursor_message(cursor: CursorState) -> ControlMessage {
    ControlMessage::Cursor {
        x: cursor.x,
        y: cursor.y,
        visible: cursor.visible,
        shape_id: cursor.shape_id,
    }
}

pub(super) async fn cursor_loop(ctx: Arc<HostCtx>) {
    let mut tick = tokio::time::interval(CURSOR_PERIOD);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut sent: BTreeMap<GuestId, CursorSent> = BTreeMap::new();
    let mut seq: u32 = 0;
    let mut last_datagram: Option<CursorState> = None;
    loop {
        tick.tick().await;
        if ctx.core.ended() {
            break;
        }
        let cursor = *lock(&ctx.core.shared.cursor);
        let (controls, connections) = {
            let links = lock(&ctx.links);
            (links.guest_controls(), links.connections())
        };
        sent.retain(|guest, _| controls.iter().any(|(id, _)| id == guest));
        let Some(cursor) = cursor else {
            continue;
        };
        let shape = ctx.core.shared.cursor_shape(cursor.shape_id);
        let now = Instant::now();
        for (guest, control) in controls {
            let last = sent.entry(guest).or_default();
            if let Some(shape) = &shape
                && last.shape != Some(shape.shape_id)
                && let Some(message) = shape_to_message(shape)
                && control.send(&message).is_ok()
            {
                last.shape = Some(shape.shape_id);
            }
            let due = last
                .stream_at
                .is_none_or(|at| now.saturating_duration_since(at) >= CURSOR_STREAM_PERIOD);
            if last.cursor != Some(cursor) && due && control.send(&cursor_message(cursor)).is_ok() {
                last.cursor = Some(cursor);
                last.stream_at = Some(now);
            }
        }
        if last_datagram != Some(cursor) && !connections.is_empty() {
            seq = seq.wrapping_add(1);
            if let Some(datagram) = control_datagram_tagged(&cursor_message(cursor), seq) {
                let datagram = Bytes::from(datagram);
                for connection in &connections {
                    let _ = connection.send_datagram(datagram.clone());
                }
            }
            last_datagram = Some(cursor);
        }
    }
}
