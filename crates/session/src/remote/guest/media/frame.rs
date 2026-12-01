use std::ops::ControlFlow;
use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_transport::media::CompleteFrame;
use coroom_transport::proto::media::Track;
use tracing::debug;

use super::Media;
use crate::SessionError;
use crate::latency::Stage;
use crate::loopback::{Compressed, extend_frame_id, send_latest};
use crate::stats::bump;

impl Media<'_> {
    pub(super) fn on_frame(
        &mut self,
        frame: CompleteFrame,
        paused: bool,
    ) -> Result<ControlFlow<()>, SessionError> {
        let CompleteFrame {
            track,
            group,
            keyframe,
            payload,
            received_at,
            ..
        } = frame;
        let core = self.core;
        let (ledger, shared) = (&core.ledger, &core.shared);
        let dropped = self.receiver.stats().dropped;
        for _ in self.dropped_seen..dropped {
            ledger.record_drop(Stage::Received);
        }
        self.dropped_seen = dropped;
        if track != Track::Video {
            return Ok(ControlFlow::Continue(()));
        }
        let frame_id = extend_frame_id(self.last_id, group);
        self.last_id = Some(frame_id);
        self.last_group = group;
        if paused {
            return Ok(ControlFlow::Continue(()));
        }
        if let Some(resume) = self.resumed.as_mut() {
            resume.first.get_or_insert(frame_id);
            resume.last = Some(frame_id);
        }
        self.watch.received_at = Some(received_at);
        self.video_arrived(received_at, group, keyframe);
        bump(&shared.counters.received);
        shared
            .counters
            .received_bytes
            .fetch_add(payload.len() as u64, Ordering::Relaxed);
        ledger.mark(frame_id, Stage::Received, received_at);
        if core.removed.load(Ordering::Acquire) || shared.stopping() {
            return Ok(ControlFlow::Break(()));
        }
        let Some(data) = self.decrypt(payload, group) else {
            return Ok(ControlFlow::Continue(()));
        };
        ledger.mark(frame_id, Stage::Decrypted, Instant::now());
        if keyframe {
            self.last_request = None;
            let _ = shared.take_keyframe_request();
        }
        ledger.record_encoded_bytes_at(data.len() as u64, received_at);
        let compressed = Compressed {
            frame_id,
            keyframe,
            data,
        };
        match send_latest(self.frames, self.evict, compressed, ledger, Stage::Decoded) {
            Ok(true) => shared.request_keyframe(),
            Ok(false) => {}
            Err(()) => return Ok(ControlFlow::Break(())),
        }
        self.request_keyframe(group);
        Ok(ControlFlow::Continue(()))
    }

    fn decrypt(&mut self, payload: Vec<u8>, group: u32) -> Option<Vec<u8>> {
        let core = self.core;
        if !core.sframe {
            return Some(payload);
        }
        let mut out = Vec::with_capacity(payload.len());
        match self.decryptor.decrypt_into(&payload, &mut out) {
            Ok((info, _))
                if info.sender_leaf == core.host_leaf.load(Ordering::Acquire)
                    && info.track == Track::Video as u8 =>
            {
                Some(out)
            }
            Ok(_) => {
                core.ledger.record_drop(Stage::Decrypted);
                None
            }
            Err(err) => {
                debug!(error = %err, group, "frame not decrypted");
                core.ledger.record_drop(Stage::Decrypted);
                core.shared.request_keyframe();
                self.request_keyframe(group);
                None
            }
        }
    }
}
