use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RumbleEffect {
    rumble: Rumble,
    length: Duration,
    delay: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Playing {
    since: Instant,
    count: u32,
}

#[derive(Debug, Clone)]
pub struct UinputRumble {
    pub(super) effects: BTreeMap<i16, RumbleEffect>,
    pub(super) playing: BTreeMap<i16, Playing>,
    pub(super) gain: u16,
    pub(super) reported: Rumble,
}

impl Default for UinputRumble {
    fn default() -> Self {
        Self {
            effects: BTreeMap::new(),
            playing: BTreeMap::new(),
            gain: u16::MAX,
            reported: Rumble::OFF,
        }
    }
}

impl UinputRumble {
    pub fn upload(&mut self, id: i16, rumble: Rumble, length_ms: u16, delay_ms: u16) {
        self.effects.insert(
            id,
            RumbleEffect {
                rumble,
                length: Duration::from_millis(u64::from(length_ms)),
                delay: Duration::from_millis(u64::from(delay_ms)),
            },
        );
    }

    pub fn erase(&mut self, id: i16) {
        self.effects.remove(&id);
        self.playing.remove(&id);
    }

    pub fn play(&mut self, id: i16, count: i32, now: Instant) {
        match u32::try_from(count) {
            Ok(count) if count > 0 && self.effects.contains_key(&id) => {
                self.playing.insert(id, Playing { since: now, count });
            }
            _ => {
                self.playing.remove(&id);
            }
        }
    }

    pub fn set_gain(&mut self, gain: i32) {
        self.gain = u16::try_from(gain.clamp(0, i32::from(u16::MAX))).unwrap_or(u16::MAX);
    }

    pub fn current(&mut self, now: Instant) -> Rumble {
        let effects = &self.effects;
        self.playing.retain(|id, playing| {
            effects
                .get(id)
                .is_some_and(|effect| Self::phase(effect, playing, now).is_some())
        });
        let gain = u32::from(self.gain);
        let scale = |value: u16| u32::from(value) * gain / u32::from(u16::MAX);
        let (mut strong, mut weak) = (0u32, 0u32);
        for (id, playing) in &self.playing {
            let Some(effect) = self.effects.get(id) else {
                continue;
            };
            if Self::phase(effect, playing, now) == Some(true) {
                strong += scale(effect.rumble.strong);
                weak += scale(effect.rumble.weak);
            }
        }
        let saturate = |value: u32| u16::try_from(value).unwrap_or(u16::MAX);
        Rumble::new(saturate(strong), saturate(weak))
    }

    pub(super) fn phase(effect: &RumbleEffect, playing: &Playing, now: Instant) -> Option<bool> {
        let elapsed = now.saturating_duration_since(playing.since);
        if effect.length.is_zero() {
            return Some(elapsed >= effect.delay);
        }
        let period = effect.length + effect.delay;
        let round = elapsed.as_nanos() / period.as_nanos();
        if round >= u128::from(playing.count) {
            return None;
        }
        let into = elapsed.as_nanos() % period.as_nanos();
        Some(into >= effect.delay.as_nanos())
    }

    pub fn poll(&mut self, now: Instant) -> Option<Rumble> {
        let current = self.current(now);
        (current != self.reported).then(|| {
            self.reported = current;
            current
        })
    }

    pub fn reported(&self) -> Rumble {
        self.reported
    }
}
