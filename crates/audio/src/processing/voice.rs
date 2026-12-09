use super::denoise::Denoiser;
use super::fallback::Fallback;
use super::stage::{NoiseStage, split};
use super::{NoiseQuality, ProcessingOptions, Vad, VoiceFrame};
use crate::platform::apm::Apm;
use crate::{AudioError, SAMPLES_PER_CHANNEL, f32_to_i16, i16_to_f32, rms_dbfs};

#[derive(Clone)]
pub struct RenderFeed {
    apm: Option<Apm>,
    scratch: [f32; SAMPLES_PER_CHANNEL],
}

impl std::fmt::Debug for RenderFeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderFeed").finish_non_exhaustive()
    }
}

impl RenderFeed {
    pub fn feed_render(&mut self, frame: &[i16], channels: u16) {
        if let Some(apm) = &self.apm {
            if frame.len() < SAMPLES_PER_CHANNEL * usize::from(channels.max(1)) {
                return;
            }
            match channels {
                2 => {
                    for (out, pair) in self.scratch.iter_mut().zip(frame.as_chunks::<2>().0) {
                        *out = (f32::from(pair[0]) + f32::from(pair[1])) / 65_536.0;
                    }
                }
                _ => i16_to_f32(frame, &mut self.scratch),
            }
            apm.analyze_render(&self.scratch);
        }
    }
}

pub struct VoiceProcessor {
    options: ProcessingOptions,
    apm: Option<Apm>,
    denoiser: Option<Denoiser>,
    gain: Option<Apm>,
    fallback: Fallback,
    vad: Vad,
    scratch: [f32; SAMPLES_PER_CHANNEL],
    render: RenderFeed,
}

impl std::fmt::Debug for VoiceProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceProcessor")
            .field("options", &self.options)
            .field("backend", &self.backend())
            .finish_non_exhaustive()
    }
}

impl VoiceProcessor {
    pub fn new(options: ProcessingOptions) -> Result<Self, AudioError> {
        let noise = match options.noise_suppression {
            true => NoiseStage::load(options.noise_quality)?,
            false => NoiseStage {
                quality: options.noise_quality,
                denoiser: None,
            },
        };
        let (first, last) = split(options, noise.denoiser.is_some());
        let apm = Apm::new(first)?;
        let gain = Apm::new(last)?;
        let denoiser = noise.denoiser;
        Ok(Self {
            options,
            render: RenderFeed {
                apm: apm.clone(),
                scratch: [0.0; SAMPLES_PER_CHANNEL],
            },
            apm,
            denoiser,
            gain,
            fallback: Fallback::new(),
            vad: Vad::new(),
            scratch: [0.0; SAMPLES_PER_CHANNEL],
        })
    }

    pub fn backend(&self) -> &'static str {
        if self.denoiser.is_some() {
            return "model";
        }
        if self.apm.is_some() {
            return "webrtc";
        }
        if self.options.is_none() {
            "none"
        } else {
            "fallback"
        }
    }

    pub fn set_noise(&mut self, stage: NoiseStage) -> Result<(), AudioError> {
        self.options.noise_quality = stage.quality;
        let denoiser = stage.denoiser.filter(|_| self.options.noise_suppression);
        let (first, last) = split(self.options, denoiser.is_some());
        if let Some(apm) = &self.apm {
            apm.configure(first);
        }
        self.gain = Apm::new(last)?;
        self.denoiser = denoiser;
        Ok(())
    }

    pub fn noise_quality(&self) -> NoiseQuality {
        self.options.noise_quality
    }

    pub fn echo_cancellation(&self) -> bool {
        self.apm.is_some() && self.options.echo_cancellation
    }

    pub fn vad(&self) -> &Vad {
        &self.vad
    }

    pub fn render_feed(&self) -> RenderFeed {
        self.render.clone()
    }

    pub fn feed_render(&mut self, frame: &[i16], channels: u16) {
        self.render.feed_render(frame, channels);
    }

    pub fn process(&mut self, frame: &mut [i16]) -> Result<VoiceFrame, AudioError> {
        let available = frame.len();
        let frame = frame
            .get_mut(..SAMPLES_PER_CHANNEL)
            .ok_or(AudioError::BufferTooSmall {
                needed: SAMPLES_PER_CHANNEL,
                available,
            })?;
        i16_to_f32(frame, &mut self.scratch);
        if let Some(apm) = &self.apm {
            apm.process_capture(&mut self.scratch)?;
        }
        if let Some(denoiser) = &mut self.denoiser {
            denoiser.process(&mut self.scratch)?;
        }
        if let Some(gain) = &self.gain {
            gain.process_capture(&mut self.scratch)?;
        }
        if self.apm.is_none() && self.gain.is_none() && !self.options.is_none() {
            let options = ProcessingOptions {
                noise_suppression: self.options.noise_suppression && self.denoiser.is_none(),
                ..self.options
            };
            let level = rms_dbfs(frame);
            self.fallback
                .process(&mut self.scratch, options, &self.vad, level);
        }
        f32_to_i16(&self.scratch, frame);
        let level_dbfs = rms_dbfs(frame);
        let speaking = self.vad.update(level_dbfs);
        Ok(VoiceFrame {
            speaking,
            level_dbfs,
        })
    }
}
