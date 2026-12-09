use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use coroom_audio::processing::NoiseStage;
use coroom_audio::{AudioFormat, AudioSink, AudioSource};
use crossbeam_channel::Sender;

use super::super::lock;
use super::{DeviceSwitchError, MAX_VOICE_GAIN, MAX_VOICES};

pub(super) const MUTED_SLOTS: usize = 2 * MAX_VOICES;
pub(super) const MUTED_USED: u64 = 1 << 32;
pub(super) const GAIN_SLOTS: usize = 2 * MAX_VOICES;
const GAIN_USED: u64 = 1 << 63;

#[derive(Debug, Default)]
pub(super) struct ControlInner {
    pub(super) mic_muted: AtomicBool,
    pub(super) game_muted: AtomicBool,
    pub(super) push_to_talk: AtomicBool,
    pub(super) talk_pressed: AtomicBool,
    pub(super) voice_allowed: AtomicBool,
    pub(super) voice_enabled: AtomicBool,
    pub(super) speaking: AtomicBool,
    pub(super) talkers: Mutex<BTreeSet<u32>>,
    pub(super) muted_voices: [AtomicU64; MUTED_SLOTS],
    pub(super) voice_gains: [AtomicU64; GAIN_SLOTS],
    pub(super) game_gain: Gain,
    pub(super) mic_gain: Gain,
    pub(super) new_mic: Pending<MicSwap>,
    pub(super) new_speaker: Pending<SpeakerSwap>,
    pub(super) new_noise: Pending<NoiseStage>,
    pub(super) speaker_format: Mutex<Option<AudioFormat>>,
    pub(super) mic_running: AtomicBool,
    pub(super) switching: Mutex<()>,
    pub(super) mic_fallback: super::fallback::Fallback,
    pub(super) speaker_fallback: super::fallback::Fallback,
    pub(super) defaults: Mutex<super::fallback::Defaults>,
}

pub(super) type MicSwap = (Box<dyn AudioSource>, Sender<Box<dyn AudioSource>>);
pub(super) type SpeakerSwap = (Box<dyn AudioSink>, Sender<Result<(), DeviceSwitchError>>);

pub(super) struct RunningFlag<'a>(&'a AtomicBool);

impl<'a> RunningFlag<'a> {
    pub(super) fn new(flag: &'a AtomicBool) -> Self {
        flag.store(true, Ordering::Release);
        Self(flag)
    }
}

impl Drop for RunningFlag<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(super) struct Pending<T> {
    ready: AtomicBool,
    value: Mutex<Option<T>>,
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self {
            ready: AtomicBool::new(false),
            value: Mutex::new(None),
        }
    }
}

impl<T> std::fmt::Debug for Pending<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending")
            .field("ready", &self.ready.load(Ordering::Relaxed))
            .finish()
    }
}

impl<T> Pending<T> {
    pub(super) fn put(&self, value: T) {
        *lock(&self.value) = Some(value);
        self.ready.store(true, Ordering::Release);
    }

    #[cfg(test)]
    pub(super) fn waiting(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    pub(super) fn take(&self) -> Option<T> {
        if !self.ready.swap(false, Ordering::AcqRel) {
            return None;
        }
        lock(&self.value).take()
    }
}

#[derive(Debug)]
pub(super) struct Gain(AtomicU32);

impl Default for Gain {
    fn default() -> Self {
        Self(AtomicU32::new(1.0f32.to_bits()))
    }
}

impl Gain {
    pub(super) fn set(&self, gain: f32) {
        self.0.store(clamp_gain(gain).to_bits(), Ordering::Release);
    }

    pub(super) fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

pub(super) fn clamp_gain(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.clamp(0.0, MAX_VOICE_GAIN)
    } else {
        1.0
    }
}

pub(super) fn gain_key(source: u32, gain: f32) -> u64 {
    GAIN_USED | (u64::from(gain.to_bits()) << 32) | u64::from(source)
}

pub(super) fn gain_slot_is(slot: u64, source: u32) -> bool {
    slot & GAIN_USED != 0 && slot as u32 == source
}

pub(super) fn gain_of(slot: u64) -> f32 {
    f32::from_bits(((slot & !GAIN_USED) >> 32) as u32)
}
