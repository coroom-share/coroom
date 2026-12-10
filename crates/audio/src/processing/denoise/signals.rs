pub(super) fn noise(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    ((*seed >> 33) as f32 / (u32::MAX >> 1) as f32) * 2.0 - 1.0
}

pub(super) fn level_db(samples: &[f32]) -> f32 {
    let power = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
    10.0 * power.max(1e-12).log10()
}

pub(super) const SECONDS: usize = 2;

pub(super) fn hiss(seconds: usize) -> Vec<f32> {
    let mut seed = 11;
    (0..48_000 * seconds)
        .map(|_| noise(&mut seed) * 0.03)
        .collect()
}

pub(super) fn clicks(seconds: usize) -> Vec<f32> {
    let mut seed = 5;
    (0..48_000 * seconds)
        .map(|n| {
            let since = (n % 7_200) as f32;
            noise(&mut seed) * 0.3 * (-since / 240.0).exp()
        })
        .collect()
}

pub(super) fn voice(seconds: usize) -> Vec<f32> {
    let mut phase = 0.0f32;
    let mut state = [0.0f32; 2];
    (0..48_000 * seconds)
        .map(|n| {
            let t = n as f32 / 48_000.0;
            let pitch = 130.0 + 25.0 * (2.0 * std::f32::consts::PI * 2.3 * t).sin();
            phase = (phase + pitch / 48_000.0).fract();
            let source = 2.0 * phase - 1.0;
            let formant = 500.0 + 400.0 * (2.0 * std::f32::consts::PI * 1.7 * t).sin().abs();
            let f = 2.0 * (std::f32::consts::PI * formant / 48_000.0).sin();
            state[0] += f * state[1];
            let high = source - state[0] - 0.3 * state[1];
            state[1] += f * high;
            let syllable = (2.0 * std::f32::consts::PI * 3.0 * t).sin().max(0.0);
            state[1] * 0.2 * syllable
        })
        .collect()
}
