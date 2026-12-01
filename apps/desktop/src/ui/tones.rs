use std::f64::consts::PI;

pub const RATE: u32 = 48_000;

pub const MAX_SECONDS: f64 = 0.6;

pub const TARGET_LOUDNESS: f64 = -17.0;

pub const PEAK: f64 = 0.5;

const EDGE_FADE: f64 = 0.004;

pub fn cue_samples(cue: coroom_ui::sound::Cue) -> Vec<f32> {
    use coroom_ui::sound::Cue;
    let (voices, level_db) = match cue {
        Cue::Hover { x } => (
            vec![
                Voice::new(
                    0.0,
                    1975.53 * (1.0 + 0.25 * f64::from(x.clamp(0.0, 1.0))),
                    0.015,
                    &PURE,
                )
                .attack(0.001)
                .decay(0.004),
            ],
            -24.0,
        ),
        Cue::Press => (
            vec![
                Voice::new(0.0, 783.99, 0.03, &MARIMBA)
                    .attack(0.001)
                    .decay(0.008)
                    .glide(0.94, 0.02),
            ],
            -14.0,
        ),
        Cue::Confirm => (
            vec![
                Voice::new(0.0, 880.00, 0.04, &CHIME)
                    .attack(0.002)
                    .decay(0.02),
                Voice::new(0.04, 1318.51, 0.04, &CHIME)
                    .attack(0.002)
                    .decay(0.025),
            ],
            -12.0,
        ),
        Cue::Toggle(on) => (
            vec![
                Voice::new(0.0, if on { 880.00 } else { 1108.73 }, 0.04, &PURE)
                    .attack(0.002)
                    .decay(0.02)
                    .glide(if on { 1.26 } else { 0.79 }, 0.03),
            ],
            -14.0,
        ),
        Cue::Open | Cue::Close => {
            let open = cue == Cue::Open;
            (
                vec![
                    Voice::new(0.0, if open { 500.0 } else { 900.0 }, 0.09, &PURE)
                        .attack(0.008)
                        .decay(0.05)
                        .glide(if open { 1.8 } else { 0.56 }, 0.08),
                ],
                -18.0,
            )
        }
        Cue::Navigate => (
            vec![
                Voice::new(0.0, 587.33, 0.12, &WARM)
                    .attack(0.015)
                    .decay(0.06)
                    .glide(1.12, 0.1),
            ],
            -18.0,
        ),
        Cue::Copied => (
            vec![Voice::new(0.0, 1567.98, 0.14, &BELL).decay(0.05)],
            -14.0,
        ),
        Cue::Error => (
            vec![
                Voice::new(0.0, 329.63, 0.07, &WARM)
                    .attack(0.004)
                    .decay(0.05),
                Voice::new(0.075, 261.63, 0.09, &WARM)
                    .attack(0.004)
                    .decay(0.06),
            ],
            -10.0,
        ),
    };
    let gain = 10f32.powf(level_db / 20.0);
    normalize(render(&voices))
        .into_iter()
        .map(|sample| sample * gain)
        .collect()
}

pub fn to_i16(samples: &[f32], gain: f32) -> Vec<i16> {
    samples
        .iter()
        .map(|s| (s * gain * 32_767.0).round().clamp(-32_768.0, 32_767.0) as i16)
        .collect()
}

pub fn wav_pcm16(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
    let data_len = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
    let block = channels * 2;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests;

mod builtin;
pub use builtin::*;

mod loudness;
mod synth;
pub use loudness::*;
use synth::*;
