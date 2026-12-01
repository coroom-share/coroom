use std::time::{Duration, Instant};

use coroom_codec::{Codec, Decoder, RawFrame, VideoFormat};
use crossbeam_channel::{Receiver, Sender};
use tracing::{debug, warn};

use super::{Compressed, DecodeControl, PipelineError, Shared, recv_or_stop, send_latest};
use crate::latency::{LatencyLedger, Stage};

mod health;
mod step;

use health::{DecodeHealth, set_decoder_label};

pub(crate) const FALLBACK_ERRORS: u32 = 4;

pub(crate) const FALLBACK_STALL: Duration = Duration::from_secs(2);

enum Step {
    Skip,
    Image(RawFrame),
    Checked,
}

struct DecodeState<'a> {
    decoder: Option<Box<dyn Decoder>>,
    control: Option<&'a DecodeControl>,
    opened_format: Option<VideoFormat>,
    unavailable: Option<(Codec, VideoFormat)>,
    health: DecodeHealth,
    last_id: Option<u64>,
    need_keyframe: bool,
    waiting: Option<(Instant, u32)>,
    last_none_request: Option<Instant>,
    decoded_size: Option<(u32, u32)>,
}

pub(crate) fn decode_loop(
    decoder: Option<Box<dyn Decoder>>,
    rx: Receiver<Compressed>,
    tx: Sender<RawFrame>,
    evict: Receiver<RawFrame>,
    shared: &Shared,
    ledger: &LatencyLedger,
    control: Option<&DecodeControl>,
) -> Result<(), PipelineError> {
    let mut state = DecodeState {
        decoder,
        control,
        opened_format: None,
        unavailable: None,
        health: DecodeHealth::default(),
        last_id: None,
        need_keyframe: control.is_some(),
        waiting: None,
        last_none_request: None,
        decoded_size: None,
    };
    while let Some(frame) = recv_or_stop(&rx, shared) {
        let now = Instant::now();
        state.prepare(frame.frame_id, shared, ledger);
        match state.decode(frame, now, shared, ledger) {
            Step::Skip => continue,
            Step::Image(image) => {
                if send_latest(&tx, &evict, image, ledger, Stage::Presented).is_err() {
                    break;
                }
            }
            Step::Checked => {}
        }
        state.fall_back(now, shared, ledger);
    }
    Ok(())
}

impl DecodeState<'_> {
    fn prepare(&mut self, frame_id: u64, shared: &Shared, ledger: &LatencyLedger) {
        let Some(control) = self.control else {
            return;
        };
        if control.take_reopen() {
            debug!("reopening the decoder");
            self.decoder = None;
            self.opened_format = None;
            self.unavailable = None;
        }
        if self
            .last_id
            .is_some_and(|last| frame_id != last.wrapping_add(1))
        {
            self.need_keyframe = true;
        }
        self.last_id = Some(frame_id);
        let Some(wanted @ (codec, format)) = control.wanted() else {
            return;
        };
        let stale = self
            .decoder
            .as_ref()
            .is_none_or(|current| current.codec() != codec)
            || self.opened_format != Some(format);
        if !stale || self.unavailable == Some(wanted) {
            return;
        }
        self.decoder = None;
        self.opened_format = None;
        self.decoded_size = None;
        match control.open(codec, format) {
            Ok(opened) => {
                set_decoder_label(ledger, codec, format, opened.backend());
                self.decoder = Some(opened);
                self.opened_format = Some(format);
                self.unavailable = None;
            }
            Err(err) => {
                warn!(%codec, %format, error = %err, "no decoder opens");
                self.unavailable = Some(wanted);
                control.give_up_codec(codec, control.announces(codec, format));
            }
        }
        self.health = DecodeHealth::default();
        self.need_keyframe = true;
        shared.request_keyframe();
    }
}
