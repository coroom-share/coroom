use super::*;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Partial {
    pub(crate) ratio: f64,
    pub(crate) amplitude: f64,
    pub(crate) decay: f64,
}

pub(crate) const fn partial(ratio: f64, amplitude: f64, decay: f64) -> Partial {
    Partial {
        ratio,
        amplitude,
        decay,
    }
}

pub(crate) const CHIME: [Partial; 2] = [partial(1.0, 1.0, 1.0), partial(2.0, 0.25, 1.0)];

pub(crate) const BELL: [Partial; 4] = [
    partial(1.0, 1.0, 1.0),
    partial(2.0, 0.30, 0.6),
    partial(2.76, 0.18, 0.45),
    partial(5.40, 0.05, 0.25),
];

pub(crate) const MARIMBA: [Partial; 3] = [
    partial(1.0, 1.0, 1.0),
    partial(3.93, 0.28, 0.25),
    partial(9.80, 0.05, 0.12),
];

pub(crate) const WARM: [Partial; 3] = [
    partial(1.0, 1.0, 1.0),
    partial(2.0, 0.22, 0.7),
    partial(3.0, 0.08, 0.5),
];

pub(crate) const PURE: [Partial; 2] = [partial(1.0, 1.0, 1.0), partial(2.0, 0.08, 1.0)];

#[derive(Debug, Clone)]
pub(crate) struct Voice {
    pub(crate) start: f64,
    pub(crate) frequency: f64,
    pub(crate) length: f64,
    pub(crate) timbre: &'static [Partial],
    pub(crate) attack: f64,
    pub(crate) decay: f64,
    pub(crate) gain: f64,
    pub(crate) glide: Option<(f64, f64)>,
}

impl Voice {
    pub(crate) fn new(start: f64, frequency: f64, length: f64, timbre: &'static [Partial]) -> Self {
        Self {
            start,
            frequency,
            length,
            timbre,
            attack: 0.005,
            decay: 0.1,
            gain: 1.0,
            glide: None,
        }
    }

    pub(crate) fn attack(mut self, seconds: f64) -> Self {
        self.attack = seconds;
        self
    }

    pub(crate) fn decay(mut self, seconds: f64) -> Self {
        self.decay = seconds;
        self
    }

    pub(crate) fn gain(mut self, gain: f64) -> Self {
        self.gain = gain;
        self
    }

    pub(crate) fn glide(mut self, ratio: f64, seconds: f64) -> Self {
        self.glide = Some((ratio, seconds));
        self
    }

    pub(crate) fn render_into(&self, out: &mut [f64]) {
        let rate = f64::from(RATE);
        let first = (self.start * rate).round() as usize;
        let count = (self.length * rate).round() as usize;
        let release = 0.02f64.min(self.length / 3.0);
        let mut phase = 0.0f64;
        for index in 0..count {
            let Some(slot) = out.get_mut(first + index) else {
                break;
            };
            let t = index as f64 / rate;
            let frequency = match self.glide {
                Some((ratio, seconds)) => self.frequency * ratio.powf((t / seconds).min(1.0)),
                None => self.frequency,
            };
            let attack = if t < self.attack {
                0.5 - 0.5 * (PI * t / self.attack).cos()
            } else {
                1.0
            };
            let left = self.length - t;
            let tail = if left < release {
                0.5 - 0.5 * (PI * left / release).cos()
            } else {
                1.0
            };
            let after = (t - self.attack).max(0.0);
            let mut sample = 0.0;
            for part in self.timbre {
                if frequency * part.ratio >= rate * 0.45 {
                    continue;
                }
                let envelope = (-after / (self.decay * part.decay)).exp();
                sample += part.amplitude * envelope * (2.0 * PI * part.ratio * phase).sin();
            }
            *slot += self.gain * attack * tail * sample;
            phase += frequency / rate;
        }
    }
}
