use sha2::{Digest, Sha256};

use super::engine::{ADVANCED_HOP, Denoiser, Frames, STANDARD_HOP, priming};
use super::model::{ADVANCED, STANDARD};
use super::stft::FFT;
use crate::SAMPLES_PER_CHANNEL;
use crate::processing::NoiseQuality;

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn the_embedded_models_are_the_published_ones() {
    assert_eq!(
        hex(STANDARD),
        "12a5fe6a28bd32ca02d2838dbed3c33954c1ca35e1e6440f47121c6b79aec859"
    );
    assert_eq!(
        hex(ADVANCED),
        "0817aa8ea292915428b9dfbe08cd39496efe7162e542b6ffe5755c5100687991"
    );
}

fn noise(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    ((*seed >> 33) as f32 / (u32::MAX >> 1) as f32) * 2.0 - 1.0
}

#[test]
fn the_framing_alone_returns_the_input_after_the_stated_delay() {
    for (hop, delay) in [(STANDARD_HOP, 864), (ADVANCED_HOP, 984)] {
        assert_eq!(FFT - hop + priming(hop), delay);
        let mut frames = Frames::new(hop);
        let mut seed = 3;
        let input: Vec<f32> = (0..SAMPLES_PER_CHANNEL * 20)
            .map(|_| noise(&mut seed) * 0.5)
            .collect();
        let mut output = input.clone();
        for frame in output.chunks_mut(SAMPLES_PER_CHANNEL) {
            frames
                .process(frame, |_| Ok::<(), ()>(()))
                .expect("framing");
        }
        assert!(output[..delay].iter().all(|sample| sample.abs() < 1e-4));
        for (index, sample) in output.iter().enumerate().skip(delay) {
            assert!(
                (sample - input[index - delay]).abs() < 1e-4,
                "hop {hop} sample {index}"
            );
        }
    }
}

fn level_db(samples: &[f32]) -> f32 {
    let power = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
    10.0 * power.max(1e-12).log10()
}

fn run(quality: NoiseQuality, input: &[f32]) -> Vec<f32> {
    let mut denoiser = Denoiser::new(quality)
        .expect("model")
        .expect("a model for this quality");
    let mut output = input.to_vec();
    for frame in output.chunks_mut(SAMPLES_PER_CHANNEL) {
        denoiser.process(frame).expect("process");
    }
    output
}

const SECONDS: usize = 2;

fn hiss(seconds: usize) -> Vec<f32> {
    let mut seed = 11;
    (0..48_000 * seconds)
        .map(|_| noise(&mut seed) * 0.03)
        .collect()
}

fn clicks(seconds: usize) -> Vec<f32> {
    let mut seed = 5;
    (0..48_000 * seconds)
        .map(|n| {
            let since = (n % 7_200) as f32;
            noise(&mut seed) * 0.3 * (-since / 240.0).exp()
        })
        .collect()
}

fn voice(seconds: usize) -> Vec<f32> {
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

#[test]
fn a_model_removes_hiss_and_typing_and_keeps_a_voice() {
    let settled = 48_000..48_000 * SECONDS;
    for quality in [NoiseQuality::Standard, NoiseQuality::Advanced] {
        for (name, input) in [("hiss", hiss(SECONDS)), ("typing", clicks(SECONDS))] {
            let output = run(quality, &input);
            assert!(output.iter().all(|sample| sample.is_finite()));
            let (before, after) = (
                level_db(&input[settled.clone()]),
                level_db(&output[settled.clone()]),
            );
            assert!(
                after < before - 20.0,
                "{quality:?} {name}: {before} to {after} dB"
            );
        }
        let input = voice(SECONDS);
        let output = run(quality, &input);
        let (before, after) = (
            level_db(&input[settled.clone()]),
            level_db(&output[settled.clone()]),
        );
        assert!(
            (after - before).abs() < 3.0,
            "{quality:?} voice: {before} to {after} dB"
        );
    }
}

#[test]
fn a_voice_over_typing_comes_out_closer_to_the_voice() {
    let (speech, typing) = (voice(SECONDS), clicks(SECONDS));
    let mixed: Vec<f32> = speech.iter().zip(&typing).map(|(a, b)| a + b).collect();
    let delay = FFT - STANDARD_HOP + priming(STANDARD_HOP);
    let output = run(NoiseQuality::Standard, &mixed);
    let error = |signal: &[f32]| -> Vec<f32> {
        (48_000..signal.len())
            .map(|index| signal[index] - speech[index - delay])
            .collect()
    };
    let delayed: Vec<f32> = std::iter::repeat_n(0.0, delay)
        .chain(mixed.iter().copied())
        .collect();
    let (before, after) = (
        level_db(&error(&delayed[..mixed.len()])),
        level_db(&error(&output)),
    );
    assert!(
        after < before - 6.0,
        "error against the voice: {before} to {after} dB"
    );
}

#[test]
fn silence_stays_silent_and_basic_has_no_model() {
    assert!(Denoiser::new(NoiseQuality::Basic).expect("basic").is_none());
    let output = run(NoiseQuality::Standard, &vec![0.0; 48_000]);
    assert!(output.iter().all(|sample| sample.abs() < 1e-4));
}

#[test]
fn the_standard_model_runs_faster_than_real_time() {
    let input = hiss(SECONDS);
    let mut denoiser = Denoiser::new(NoiseQuality::Standard)
        .expect("model")
        .expect("standard");
    let mut output = input.clone();
    let start = std::time::Instant::now();
    for frame in output.chunks_mut(SAMPLES_PER_CHANNEL) {
        denoiser.process(frame).expect("process");
    }
    let took = start.elapsed();
    coroom_testkit::timing_assert!(
        took < std::time::Duration::from_secs(SECONDS as u64),
        "{SECONDS} s of voice took {took:?}"
    );
}
