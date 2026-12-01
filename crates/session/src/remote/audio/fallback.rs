use std::sync::atomic::{AtomicBool, Ordering};

use coroom_audio::{AudioError, AudioFormat, AudioSink, AudioSource};

use super::super::{Core, Trouble, lock};
use super::AudioControl;

pub(super) type OpenMic = fn() -> Result<Box<dyn AudioSource>, AudioError>;
pub(super) type OpenOutput = fn(AudioFormat) -> Result<Box<dyn AudioSink>, AudioError>;

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Defaults {
    pub(super) mic: Option<OpenMic>,
    pub(super) output: Option<OpenOutput>,
}

#[derive(Debug, Default)]
pub(super) struct Fallback {
    lost: AtomicBool,
    pending: AtomicBool,
}

impl AudioControl {
    pub(crate) fn fall_back_to_system_devices(&self) {
        self.set_defaults(Defaults {
            mic: Some(|| coroom_audio::mic_source(None)),
            output: Some(|format| coroom_audio::playback_sink(None, format)),
        });
    }

    pub(super) fn set_defaults(&self, defaults: Defaults) {
        *lock(&self.inner.defaults) = defaults;
    }

    fn fallback(&self, output: bool) -> &Fallback {
        if output {
            &self.inner.speaker_fallback
        } else {
            &self.inner.mic_fallback
        }
    }
}

pub(super) fn device_lost(core: &Core, control: &AudioControl, output: bool) {
    let state = control.fallback(output);
    state.lost.store(true, Ordering::Release);
    core.trouble(
        Trouble::AudioDeviceLost {
            output,
            fell_back: false,
        },
        true,
    );
    let defaults = *lock(&control.inner.defaults);
    if (output && defaults.output.is_none()) || (!output && defaults.mic.is_none()) {
        return;
    }
    if state.pending.swap(true, Ordering::AcqRel) {
        return;
    }
    let control = control.clone();
    let spawned = std::thread::Builder::new()
        .name("audio-fallback".into())
        .spawn(move || {
            let switched = match (defaults.mic, defaults.output) {
                (_, Some(open)) if output => open_default_output(&control, open),
                (Some(open), _) => open()
                    .map_err(|err| err.to_string())
                    .and_then(|mic| control.replace_mic(mic).map_err(|err| err.to_string())),
                _ => Err("no default device".to_owned()),
            };
            if let Err(err) = switched {
                control.fallback(output).pending.store(false, Ordering::Release);
                tracing::warn!(output, error = %err, "the system default audio device does not open");
            }
        });
    if let Err(err) = spawned {
        state.pending.store(false, Ordering::Release);
        tracing::warn!(error = %err, "no audio fallback thread");
    }
}

fn open_default_output(control: &AudioControl, open: OpenOutput) -> Result<(), String> {
    let format = control
        .speaker_format()
        .ok_or_else(|| "the output is not running".to_owned())?;
    let sink = open(format).map_err(|err| err.to_string())?;
    control.replace_speaker(sink).map_err(|err| err.to_string())
}

pub(super) fn device_adopted(core: &Core, control: &AudioControl, output: bool) {
    let state = control.fallback(output);
    if state.pending.swap(false, Ordering::AcqRel) {
        if state.lost.load(Ordering::Acquire) {
            core.trouble(
                Trouble::AudioDeviceLost {
                    output,
                    fell_back: true,
                },
                true,
            );
        }
        return;
    }
    if state.lost.swap(false, Ordering::AcqRel) {
        core.trouble(
            Trouble::AudioDeviceLost {
                output,
                fell_back: true,
            },
            false,
        );
    }
}
