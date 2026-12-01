use std::sync::Arc;

use coroom_codec::{CodecError, EncodedFrame, EncodedSlice, Encoder, PixelFormat, RawFrame};
use tracing::{debug, info};

use super::EncodeState;
use crate::loopback::{EncodeControl, PipelineError, Shared};
use crate::preview::PreviewTap;

pub(super) enum Outcome {
    Encoded(Option<EncodedFrame>),
    GpuImport(String),
    Nothing,
}

pub(super) fn can_repeat(raw: &RawFrame) -> bool {
    match &raw.gpu {
        None => true,
        #[cfg(unix)]
        Some(coroom_codec::GpuImage::DmaBuf(_)) => true,
        Some(_) => false,
    }
}

pub(super) fn recycle(raw: RawFrame) {
    if raw.gpu.is_none() && matches!(raw.format, PixelFormat::Bgra | PixelFormat::Rgba16F) {
        coroom_capture::pool::give(raw.data);
    }
}

fn concat_slices(slices: Vec<EncodedSlice>, out: &mut Vec<u8>) -> Option<EncodedFrame> {
    out.clear();
    let first = slices.first()?;
    let encoded = EncodedFrame {
        frame_id: first.frame_id,
        keyframe: slices.iter().any(|slice| slice.keyframe),
    };
    for slice in &slices {
        out.extend_from_slice(&slice.data);
    }
    Some(encoded)
}

pub(super) fn run(
    encoder: &mut dyn Encoder,
    raw: Option<&RawFrame>,
    data: &mut Vec<u8>,
) -> Result<Outcome, PipelineError> {
    Ok(match raw {
        Some(raw) => match encoder.encode_into(raw, data) {
            Ok(encoded) => Outcome::Encoded(encoded),
            Err(CodecError::GpuImport(what)) => Outcome::GpuImport(what),
            Err(err) => return Err(PipelineError::Codec(err)),
        },
        None => match encoder.repeat_last() {
            Some(slices) => {
                Outcome::Encoded(concat_slices(slices.map_err(PipelineError::Codec)?, data))
            }
            None => Outcome::Nothing,
        },
    })
}

impl EncodeState {
    pub(super) fn stash(&mut self, raw: Option<RawFrame>, tap: Option<&Arc<PreviewTap>>) {
        if let Some(old) = self.last.take() {
            recycle(old);
        }
        let Some(raw) = raw else {
            return;
        };
        self.last_id = Some(raw.frame_id);
        let raw = match tap {
            Some(tap) if tap.wants(&raw) => match self.preview.offer(Arc::clone(tap), raw) {
                Some(back) => back,
                None => return,
            },
            _ => raw,
        };
        if can_repeat(&raw) {
            self.last = Some(raw);
        } else {
            recycle(raw);
        }
    }

    pub(super) fn note_output_size(
        &mut self,
        encoder: &dyn Encoder,
        control: Option<&EncodeControl>,
        shared: &Shared,
    ) {
        if let Some(size) = encoder.output_size()
            && self.output_size != Some(size)
        {
            self.output_size = Some(size);
            match shared.captured_size() {
                Some(captured) if captured != size => info!(
                    width = size.0,
                    height = size.1,
                    captured_width = captured.0,
                    captured_height = captured.1,
                    "stream reduced to the resolution cap"
                ),
                _ => debug!(width = size.0, height = size.1, "stream size"),
            }
            if let Some(control) = control {
                control.output_size_changed(size);
            }
        }
        match encoder.cpu_scale() {
            Some(scale) => {
                shared.counters.record_scale(scale.took);
                if self.scaling != Some((scale.from, scale.to)) {
                    self.scaling = Some((scale.from, scale.to));
                    info!(
                        %scale,
                        "CPU reduction to the resolution cap (libswscale); its cost goes in the \
                         host's periodic line"
                    );
                }
            }
            None => self.scaling = None,
        }
    }
}
