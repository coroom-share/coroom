use std::sync::Arc;
use std::sync::atomic::Ordering;

use tracing::debug;

use super::super::lock;
use super::slots::{ControlInner, MUTED_USED, clamp_gain, gain_key, gain_of, gain_slot_is};

#[derive(Debug, Clone, Default)]
pub struct AudioControl {
    pub(super) inner: Arc<ControlInner>,
}

impl AudioControl {
    pub fn toggle_mic(&self) -> bool {
        !self.inner.mic_muted.fetch_xor(true, Ordering::AcqRel)
    }

    pub fn set_mic_muted(&self, muted: bool) {
        self.inner.mic_muted.store(muted, Ordering::Release);
    }

    pub fn mic_muted(&self) -> bool {
        self.inner.mic_muted.load(Ordering::Acquire)
    }

    pub fn toggle_game(&self) -> bool {
        !self.inner.game_muted.fetch_xor(true, Ordering::AcqRel)
    }

    pub fn set_game_muted(&self, muted: bool) {
        self.inner.game_muted.store(muted, Ordering::Release);
    }

    pub fn game_muted(&self) -> bool {
        self.inner.game_muted.load(Ordering::Acquire)
    }

    pub fn set_game_gain(&self, gain: f32) {
        self.inner.game_gain.set(gain);
    }

    pub fn game_gain(&self) -> f32 {
        self.inner.game_gain.get()
    }

    pub fn set_mic_gain(&self, gain: f32) {
        self.inner.mic_gain.set(gain);
    }

    pub fn mic_gain(&self) -> f32 {
        self.inner.mic_gain.get()
    }

    pub fn set_talk_pressed(&self, pressed: bool) {
        self.inner.talk_pressed.store(pressed, Ordering::Release);
    }

    pub fn push_to_talk(&self) -> bool {
        self.inner.push_to_talk.load(Ordering::Acquire)
    }

    pub(crate) fn set_push_to_talk(&self, enabled: bool) {
        self.inner.push_to_talk.store(enabled, Ordering::Release);
    }

    pub fn voice_allowed(&self) -> bool {
        self.inner.voice_allowed.load(Ordering::Acquire)
    }

    pub(crate) fn set_voice_allowed(&self, allowed: bool) {
        self.inner.voice_allowed.store(allowed, Ordering::Release);
    }

    pub fn voice_enabled(&self) -> bool {
        self.inner.voice_enabled.load(Ordering::Acquire)
    }

    pub(crate) fn set_voice_enabled(&self, enabled: bool) {
        self.inner.voice_enabled.store(enabled, Ordering::Release);
    }

    pub fn speaking(&self) -> bool {
        self.inner.speaking.load(Ordering::Acquire)
    }

    pub(crate) fn set_speaking(&self, speaking: bool) -> bool {
        self.inner.speaking.swap(speaking, Ordering::AcqRel) != speaking
    }

    pub fn set_voice_muted(&self, source: u32, muted: bool) {
        let key = MUTED_USED | u64::from(source);
        let slots = &self.inner.muted_voices;
        if !muted {
            for slot in slots {
                let _ = slot.compare_exchange(key, 0, Ordering::AcqRel, Ordering::Acquire);
            }
        } else if !slots.iter().any(|slot| slot.load(Ordering::Acquire) == key)
            && !slots.iter().any(|slot| {
                slot.compare_exchange(0, key, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            })
        {
            debug!(source, "no room to mute more voices");
        }
    }

    pub fn voice_muted(&self, source: u32) -> bool {
        let key = MUTED_USED | u64::from(source);
        self.inner
            .muted_voices
            .iter()
            .any(|slot| slot.load(Ordering::Relaxed) == key)
    }

    pub fn set_voice_gain(&self, source: u32, gain: f32) {
        let gain = clamp_gain(gain);
        let slots = &self.inner.voice_gains;
        let wanted = (gain != 1.0).then(|| gain_key(source, gain));
        for slot in slots {
            let current = slot.load(Ordering::Acquire);
            if gain_slot_is(current, source) {
                let new = wanted.unwrap_or(0);
                let _ = slot.compare_exchange(current, new, Ordering::AcqRel, Ordering::Acquire);
                return;
            }
        }
        if let Some(key) = wanted
            && !slots.iter().any(|slot| {
                slot.compare_exchange(0, key, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            })
        {
            debug!(source, "no room for more voices with their own volume");
        }
    }

    pub fn voice_gain(&self, source: u32) -> f32 {
        self.inner
            .voice_gains
            .iter()
            .map(|slot| slot.load(Ordering::Relaxed))
            .find(|slot| gain_slot_is(*slot, source))
            .map_or(1.0, gain_of)
    }

    pub fn talkers(&self) -> Vec<u32> {
        lock(&self.inner.talkers).iter().copied().collect()
    }

    pub(crate) fn set_talker(&self, who: u32, speaking: bool) {
        let mut talkers = lock(&self.inner.talkers);
        if speaking {
            talkers.insert(who);
        } else {
            talkers.remove(&who);
        }
    }

    pub fn status_label(&self) -> String {
        let mic = if !self.voice_enabled() {
            "no microphone"
        } else if !self.voice_allowed() {
            "no voice permission"
        } else if self.mic_muted() {
            "microphone muted"
        } else if self.push_to_talk() {
            if self.speaking() {
                "talking (push to talk)"
            } else {
                "push to talk"
            }
        } else if self.speaking() {
            "talking (voice activity)"
        } else {
            "microphone open (voice activity)"
        };
        if self.game_muted() {
            format!("{mic} · game muted")
        } else {
            mic.to_owned()
        }
    }
}

pub fn talker_label(who: u32) -> String {
    if who == 0 {
        "host".to_owned()
    } else {
        format!("guest {who}")
    }
}
