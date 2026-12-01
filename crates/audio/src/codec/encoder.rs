use opusic_c::{Application, Bitrate, Encoder, InbandFec, SampleRate, Signal};

use super::{DRED_FRAMES, Profile, VOICE_EXPECTED_LOSS, codec_error, dred_available};
use crate::AudioError;

pub struct OpusEncoder {
    inner: Encoder,
    profile: Profile,
    frame_samples: usize,
    bitrate: u32,
    dred: bool,
}

impl std::fmt::Debug for OpusEncoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpusEncoder")
            .field("profile", &self.profile)
            .field("bitrate", &self.bitrate)
            .field("dred", &self.dred)
            .finish_non_exhaustive()
    }
}

impl OpusEncoder {
    pub fn new(profile: Profile) -> Result<Self, AudioError> {
        let application = match profile {
            Profile::Game => Application::LowDelay,
            Profile::Voice => Application::Voip,
        };
        let mut inner = Encoder::new(profile.channels(), SampleRate::Hz48000, application)
            .map_err(codec_error("could not create the encoder"))?;
        let setup = codec_error("could not configure the encoder");
        inner.set_complexity(9).map_err(&setup)?;
        inner.set_vbr(true).map_err(&setup)?;
        inner.set_vbr_constraint(true).map_err(&setup)?;
        let mut dred = false;
        match profile {
            Profile::Game => {
                inner.set_signal(Signal::Music).map_err(&setup)?;
            }
            Profile::Voice => {
                inner.set_signal(Signal::Voice).map_err(&setup)?;
                inner.set_dtx(true).map_err(&setup)?;
                inner.set_inband_fec(InbandFec::Mode1).map_err(&setup)?;
                inner.set_packet_loss(VOICE_EXPECTED_LOSS).map_err(&setup)?;
                if dred_available() {
                    dred = inner.set_dred_duration(DRED_FRAMES).is_ok();
                }
            }
        }
        let mut encoder = Self {
            inner,
            profile,
            frame_samples: profile.format().samples_per_frame(),
            bitrate: 0,
            dred,
        };
        encoder.set_bitrate(profile.default_bitrate())?;
        Ok(encoder)
    }

    pub fn profile(&self) -> Profile {
        self.profile
    }

    pub fn set_bitrate(&mut self, bits_per_second: u32) -> Result<u32, AudioError> {
        let (min, max) = self.profile.bitrate_range();
        let bitrate = bits_per_second.clamp(min, max);
        self.inner
            .set_bitrate(Bitrate::Value(bitrate))
            .map_err(codec_error("could not set the bitrate"))?;
        self.bitrate = bitrate;
        Ok(bitrate)
    }

    pub fn bitrate(&self) -> u32 {
        self.bitrate
    }

    pub fn set_expected_loss(&mut self, percent: u8) -> Result<(), AudioError> {
        self.inner
            .set_packet_loss(percent.min(100))
            .map_err(codec_error("could not set the expected loss"))
    }

    pub fn fec(&self) -> bool {
        self.profile == Profile::Voice
    }

    pub fn dred(&self) -> bool {
        self.dred
    }

    pub fn lookahead(&mut self) -> Result<usize, AudioError> {
        self.inner
            .get_look_ahead()
            .map(|samples| samples as usize)
            .map_err(codec_error("could not read the lookahead"))
    }

    pub fn encode(&mut self, pcm: &[i16], out: &mut [u8]) -> Result<usize, AudioError> {
        if pcm.len() != self.frame_samples && pcm.len() != 2 * self.frame_samples {
            return Err(AudioError::BufferTooSmall {
                needed: self.frame_samples,
                available: pcm.len(),
            });
        }
        let input: &[u16] = bytemuck::cast_slice(pcm);
        self.inner
            .encode_to_slice(input, out)
            .map_err(codec_error("could not encode the frame"))
    }
}
