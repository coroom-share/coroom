use opusic_c::{Decoder, SampleRate};

use super::{Profile, Recovery, codec_error, is_silk_or_hybrid};
use crate::AudioError;
use crate::platform::dred::Inner;

pub struct OpusDecoder {
    inner: Inner,
    frame_samples: usize,
}

impl std::fmt::Debug for OpusDecoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpusDecoder")
            .field("frame_samples", &self.frame_samples)
            .finish_non_exhaustive()
    }
}

impl OpusDecoder {
    pub fn new(profile: Profile) -> Result<Self, AudioError> {
        let decoder = Decoder::new(profile.channels(), SampleRate::Hz48000)
            .map_err(codec_error("could not create the decoder"))?;
        let inner = Inner::new(decoder, profile == Profile::Voice)
            .map_err(codec_error("could not create the DRED decoder"))?;
        Ok(Self {
            inner,
            frame_samples: profile.format().samples_per_frame(),
        })
    }

    fn decoder(&mut self) -> &mut Decoder {
        self.inner.decoder()
    }

    fn frame<'a>(&self, out: &'a mut [i16]) -> Result<&'a mut [u16], AudioError> {
        self.frames(1, out)
    }

    fn frames<'a>(&self, frames: usize, out: &'a mut [i16]) -> Result<&'a mut [u16], AudioError> {
        let available = out.len();
        let needed = self.frame_samples * frames.clamp(1, 2);
        let frame = out
            .get_mut(..needed)
            .ok_or(AudioError::BufferTooSmall { needed, available })?;
        Ok(bytemuck::cast_slice_mut(frame))
    }

    pub fn decode_frames(
        &mut self,
        packet: Option<&[u8]>,
        frames: usize,
        out: &mut [i16],
    ) -> Result<usize, AudioError> {
        let channels = self.frame_samples / crate::SAMPLES_PER_CHANNEL;
        let frame = self.frames(frames, out)?;
        let decoded = self
            .decoder()
            .decode_to_slice(packet.unwrap_or(&[]), frame, false)
            .map_err(codec_error("could not decode the frame"))?;
        Ok(decoded * channels)
    }

    pub fn decode(&mut self, packet: Option<&[u8]>, out: &mut [i16]) -> Result<usize, AudioError> {
        self.decode_frames(packet, 1, out)
    }

    pub fn recover(
        &mut self,
        next: Option<&[u8]>,
        next_fec: bool,
        next_dred: bool,
        out: &mut [i16],
    ) -> Result<Recovery, AudioError> {
        if let Some(next) = next.filter(|packet| !packet.is_empty()) {
            if next_fec && is_silk_or_hybrid(next) {
                let frame = self.frame(out)?;
                if self
                    .decoder()
                    .decode_to_slice(next, frame, true)
                    .is_ok_and(|samples| samples > 0)
                {
                    return Ok(Recovery::Fec);
                }
            }
            if next_dred {
                let frame = self.frame(out)?;
                if self.inner.decode_dred(next, frame) {
                    return Ok(Recovery::Dred);
                }
            }
        }
        self.decode(None, out)?;
        Ok(Recovery::Plc)
    }
}
