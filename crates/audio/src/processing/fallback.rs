use super::{ProcessingOptions, Vad};

#[derive(Debug, Clone)]
pub(super) struct Fallback {
    gate_gain: f32,
    agc_gain_db: f32,
}

impl Fallback {
    const TARGET_DBFS: f32 = -20.0;
    const MAX_GAIN_DB: f32 = 18.0;
    const MIN_GAIN_DB: f32 = -6.0;
    const STEP_DB: f32 = 0.03;

    pub(super) fn new() -> Self {
        Self {
            gate_gain: 1.0,
            agc_gain_db: 0.0,
        }
    }

    pub(super) fn process(
        &mut self,
        frame: &mut [f32],
        options: ProcessingOptions,
        vad: &Vad,
        level: f32,
    ) {
        if options.noise_suppression {
            let open = level > vad.floor_dbfs() + 6.0;
            let wanted = if open { 1.0 } else { 0.125 };
            let rate = if open { 0.5 } else { 0.2 };
            self.gate_gain += (wanted - self.gate_gain) * rate;
        } else {
            self.gate_gain = 1.0;
        }
        if options.gain_control && vad.speaking() {
            let error = Self::TARGET_DBFS - (level + self.agc_gain_db);
            self.agc_gain_db += error.clamp(-Self::STEP_DB, Self::STEP_DB);
            self.agc_gain_db = self.agc_gain_db.clamp(Self::MIN_GAIN_DB, Self::MAX_GAIN_DB);
        } else if !options.gain_control {
            self.agc_gain_db = 0.0;
        }
        let gain = self.gate_gain * 10f32.powf(self.agc_gain_db / 20.0);
        if (gain - 1.0).abs() > 1e-4 {
            for sample in frame.iter_mut() {
                *sample = soft_limit(*sample * gain);
            }
        }
    }
}

pub(super) const SOFT_KNEE: f32 = 0.7;

pub(super) fn soft_limit(x: f32) -> f32 {
    let magnitude = x.abs();
    if magnitude <= SOFT_KNEE {
        return x;
    }
    let headroom = 1.0 - SOFT_KNEE;
    let limited = SOFT_KNEE + headroom * ((magnitude - SOFT_KNEE) / headroom).tanh();
    limited.copysign(x)
}
