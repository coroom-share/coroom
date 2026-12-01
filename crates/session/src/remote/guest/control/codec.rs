use std::sync::atomic::Ordering;
use std::time::Duration;

use coroom_codec::{Codec, VideoFormat, decoder_label, decoder_supports};
use coroom_transport::media::MediaReceiver;
use coroom_transport::proto::control::ControlMessage;
use coroom_transport::proto::media::Track;
use tracing::debug;

use super::super::super::negotiate::{codec_from_wire, format_from_wire};
use super::super::super::{Core, SessionEvent, lock};
use crate::loopback::DecodeControl;

pub(crate) fn select_codec(
    core: &Core,
    decode: &DecodeControl,
    codec: Codec,
    format: VideoFormat,
    restart: bool,
) {
    if restart {
        decode.restart();
        return;
    }
    decode.request(codec, format);
    let backend = decode
        .set
        .available()
        .iter()
        .find(|&&(c, backend)| c == codec && decoder_supports(c, backend, format))
        .map(|(_, backend)| *backend);
    let detail = match backend {
        Some(backend) => {
            let label = decoder_label(codec, backend);
            if format.is_default() {
                format!("decoded by {label}")
            } else {
                format!("decoded by {label} · {format}")
            }
        }
        None => format!("no decoder for this codec in {format}"),
    };
    core.emit(SessionEvent::VideoCodec { codec, detail });
}

pub(super) struct CodecState {
    first: bool,
}

impl Default for CodecState {
    fn default() -> Self {
        Self { first: true }
    }
}

impl CodecState {
    pub(super) fn on_selected(
        &mut self,
        core: &Core,
        receiver: &MediaReceiver,
        decode: &DecodeControl,
        message: ControlMessage,
    ) {
        let ControlMessage::CodecSelected {
            codec,
            fps,
            chroma,
            color,
            ..
        } = message
        else {
            return;
        };
        receiver.set_track_interval(
            Track::Video,
            Duration::from_secs_f64(1.0 / f64::from(fps.max(1))),
        );
        let selected = codec_from_wire(codec);
        let format = format_from_wire(chroma, color);
        let restart = !self.first && decode.wanted() == Some((selected, format));
        self.first = false;
        {
            let mut held = lock(&core.held_codec);
            if core.video_paused.load(Ordering::Acquire) {
                debug!(codec = %selected, %format, "codec chosen with video off");
                *held = Some((selected, format));
                return;
            }
        }
        select_codec(core, decode, selected, format, restart);
    }
}
