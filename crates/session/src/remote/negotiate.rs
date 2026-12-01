mod capabilities;
mod convert;

use std::sync::Arc;

use coroom_capture::CursorShape;
use coroom_codec::{Backend, Codec, DecoderBackend, EncoderSet, VideoFormat};
use coroom_transport::proto::control::{CURSOR_MAX_SIDE, ControlMessage};

pub use capabilities::GuestCapabilities;
pub use convert::{codec_from_wire, codec_to_wire, format_from_wire, format_to_wire};

pub fn choose_format(
    codec: Codec,
    candidates: &[VideoFormat],
    host: &EncoderSet,
    guests: &[GuestCapabilities],
) -> VideoFormat {
    candidates
        .iter()
        .copied()
        .find(|&format| {
            host.supports(codec, format) && guests.iter().all(|guest| guest.accepts(codec, format))
        })
        .unwrap_or(VideoFormat::SDR_420)
}

pub fn format_shortfall(
    codec: Codec,
    wanted: VideoFormat,
    chosen: VideoFormat,
    host: &EncoderSet,
    guests: &[(String, GuestCapabilities)],
) -> Option<String> {
    if wanted == chosen {
        return None;
    }
    let reason = if !host.supports(codec, wanted) {
        format!("this computer does not encode {codec} in {wanted}")
    } else {
        let names: Vec<&str> = guests
            .iter()
            .filter(|(_, caps)| !caps.accepts(codec, wanted))
            .map(|(name, _)| name.as_str())
            .collect();
        if names.is_empty() {
            return None;
        }
        let verb = if names.len() == 1 {
            "does not accept"
        } else {
            "do not accept"
        };
        format!(
            "{} {verb} it (turned off in Settings → Video on their computer, or their computer \
             does not decode it in {codec})",
            names.join(", ")
        )
    };
    Some(format!(
        "You asked for {wanted}, but the video is in {chosen}: {reason}."
    ))
}

pub fn choose_codec(
    host: &[(Codec, Backend)],
    guests: &[Vec<(Codec, DecoderBackend)>],
) -> Option<Codec> {
    if guests.is_empty() {
        return None;
    }
    Codec::PREFERENCE
        .iter()
        .enumerate()
        .filter_map(|(rank, &codec)| {
            let host_hw = host
                .iter()
                .filter(|(c, _)| *c == codec)
                .map(|(_, backend)| backend.is_hardware())
                .reduce(|a, b| a || b)?;
            let mut guests_hw = true;
            for decoders in guests {
                let hw = decoders
                    .iter()
                    .filter(|(c, _)| *c == codec)
                    .map(|(_, backend)| backend.is_hardware())
                    .reduce(|a, b| a || b)?;
                guests_hw &= hw;
            }
            Some(((host_hw, guests_hw, std::cmp::Reverse(rank)), codec))
        })
        .max_by_key(|(score, _)| *score)
        .map(|(_, codec)| codec)
}

pub fn shape_to_message(shape: &CursorShape) -> Option<ControlMessage> {
    let side = |value: u32| u16::try_from(value).ok().filter(|v| *v <= CURSOR_MAX_SIDE);
    Some(ControlMessage::CursorShape {
        shape_id: shape.shape_id,
        width: side(shape.width)?,
        height: side(shape.height)?,
        hotspot_x: side(shape.hotspot_x)?,
        hotspot_y: side(shape.hotspot_y)?,
        rgba: shape.rgba.clone(),
    })
}

pub fn shape_from_message(
    shape_id: u64,
    (width, height): (u16, u16),
    (hotspot_x, hotspot_y): (u16, u16),
    rgba: Vec<u8>,
) -> Option<Arc<CursorShape>> {
    let shape = CursorShape {
        shape_id,
        width: u32::from(width),
        height: u32::from(height),
        hotspot_x: u32::from(hotspot_x),
        hotspot_y: u32::from(hotspot_y),
        rgba,
    };
    shape.is_valid().then(|| Arc::new(shape))
}
