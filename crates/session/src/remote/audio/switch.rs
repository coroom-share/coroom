use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use coroom_audio::processing::{NoiseQuality, NoiseStage};
use coroom_audio::{AudioConfig, AudioError, AudioFormat, AudioSink, AudioSource};
use crossbeam_channel::RecvTimeoutError;

use super::super::lock;
use super::{AudioControl, DeviceSwitchError};

const SWITCH_POLL: Duration = Duration::from_millis(50);
const SWITCH_PICKUP: Duration = Duration::from_secs(2);
const SWITCH_ANSWER: Duration = Duration::from_secs(15);

fn gone_or_timeout(gone: bool) -> DeviceSwitchError {
    if gone {
        DeviceSwitchError::NotRunning
    } else {
        DeviceSwitchError::Timeout
    }
}

impl AudioControl {
    pub fn set_noise_quality(&self, quality: NoiseQuality) -> Result<(), AudioError> {
        let stage = NoiseStage::load(quality)?;
        self.inner.new_noise.put(stage);
        Ok(())
    }

    pub fn replace_mic(&self, mut mic: Box<dyn AudioSource>) -> Result<(), DeviceSwitchError> {
        let _one = lock(&self.inner.switching);
        let running = || self.inner.mic_running.load(Ordering::Acquire);
        if !running() {
            return Err(DeviceSwitchError::NotRunning);
        }
        mic.start(&AudioConfig::voice())
            .map_err(DeviceSwitchError::Open)?;
        let (back_tx, back_rx) = crossbeam_channel::bounded(1);
        self.inner.new_mic.put((mic, back_tx));
        let deadline = Instant::now() + SWITCH_PICKUP;
        loop {
            match back_rx.recv_timeout(SWITCH_POLL) {
                Ok(mut old) => {
                    old.stop();
                    return Ok(());
                }
                Err(RecvTimeoutError::Disconnected) => return Err(DeviceSwitchError::NotRunning),
                Err(RecvTimeoutError::Timeout) => {
                    let gone = !running();
                    if (gone || Instant::now() >= deadline)
                        && let Some((mut mic, _)) = self.inner.new_mic.take()
                    {
                        mic.stop();
                        return Err(gone_or_timeout(gone));
                    }
                }
            }
        }
    }

    pub fn replace_speaker(&self, speaker: Box<dyn AudioSink>) -> Result<(), DeviceSwitchError> {
        let _one = lock(&self.inner.switching);
        let running = || self.speaker_format().is_some();
        if !running() {
            return Err(DeviceSwitchError::NotRunning);
        }
        let (reply_tx, reply_rx) = crossbeam_channel::bounded(1);
        self.inner.new_speaker.put((speaker, reply_tx));
        let started = Instant::now();
        loop {
            match reply_rx.recv_timeout(SWITCH_POLL) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Disconnected) => return Err(DeviceSwitchError::NotRunning),
                Err(RecvTimeoutError::Timeout) => {
                    let gone = !running();
                    if (gone || started.elapsed() >= SWITCH_PICKUP)
                        && self.inner.new_speaker.take().is_some()
                    {
                        return Err(gone_or_timeout(gone));
                    }
                    if started.elapsed() >= SWITCH_ANSWER {
                        return Err(DeviceSwitchError::Timeout);
                    }
                }
            }
        }
    }

    pub fn speaker_format(&self) -> Option<AudioFormat> {
        *lock(&self.inner.speaker_format)
    }

    pub(super) fn set_speaker_format(&self, format: Option<AudioFormat>) {
        *lock(&self.inner.speaker_format) = format;
    }
}
