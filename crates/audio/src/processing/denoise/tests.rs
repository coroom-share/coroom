use coroom_denoise::Variant;
use sha2::{Digest, Sha256};

use super::backend::Backend;
use super::engine::{ADVANCED_HOP, Denoiser, Frames, STANDARD_HOP, priming};
use super::signals::{SECONDS, clicks, hiss, level_db, noise, voice};
use super::stft::{BINS, FFT, Stft};
use crate::processing::NoiseQuality;
use crate::{AudioError, SAMPLES_PER_CHANNEL};

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn the_embedded_models_are_the_published_ones() {
    assert_eq!(
        hex(Variant::Medium.model()),
        "12a5fe6a28bd32ca02d2838dbed3c33954c1ca35e1e6440f47121c6b79aec859"
    );
    assert_eq!(
        hex(Variant::Large.model()),
        "0817aa8ea292915428b9dfbe08cd39496efe7162e542b6ffe5755c5100687991"
    );
}

#[test]
fn the_framing_alone_returns_the_input_after_the_stated_delay() {
    for (hop, delay) in [(STANDARD_HOP, 864), (ADVANCED_HOP, 984)] {
        assert_eq!(FFT - hop + priming(hop), delay);
        let mut frames = Frames::new(hop);
        let (mut stft, mut spectrum) = (Stft::new(hop), vec![0.0; BINS * 2]);
        let mut seed = 3;
        let input: Vec<f32> = (0..SAMPLES_PER_CHANNEL * 20)
            .map(|_| noise(&mut seed) * 0.5)
            .collect();
        let mut output = input.clone();
        for frame in output.chunks_mut(SAMPLES_PER_CHANNEL) {
            frames
                .process(frame, |input, output| {
                    stft.analyze(input, &mut spectrum);
                    stft.synthesize(&spectrum, output);
                    Ok::<(), ()>(())
                })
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

type Load = fn(NoiseQuality) -> Result<Option<Backend>, AudioError>;

const ENGINES: [Load; 2] = [Backend::load, Backend::tract];

const MODELS: [NoiseQuality; 2] = [NoiseQuality::Standard, NoiseQuality::Advanced];

fn denoiser(load: Load, quality: NoiseQuality) -> Denoiser {
    Denoiser::with(quality, load)
        .expect("model")
        .expect("a model for this quality")
}

fn run(load: Load, quality: NoiseQuality, input: &[f32]) -> Vec<f32> {
    let mut denoiser = denoiser(load, quality);
    let mut output = input.to_vec();
    for frame in output.chunks_mut(SAMPLES_PER_CHANNEL) {
        denoiser.process(frame).expect("process");
    }
    output
}

#[test]
fn both_engines_remove_hiss_and_typing_and_keep_a_voice() {
    let settled = 48_000..48_000 * SECONDS;
    for load in ENGINES {
        for quality in MODELS {
            let engine = denoiser(load, quality).engine();
            for (name, input) in [("hiss", hiss(SECONDS)), ("typing", clicks(SECONDS))] {
                let output = run(load, quality, &input);
                assert!(output.iter().all(|sample| sample.is_finite()));
                let before = level_db(&input[settled.clone()]);
                let after = level_db(&output[settled.clone()]);
                assert!(
                    after < before - 20.0,
                    "{engine} {quality:?} {name}: {before} to {after} dB"
                );
            }
            let input = voice(SECONDS);
            let output = run(load, quality, &input);
            let before = level_db(&input[settled.clone()]);
            let after = level_db(&output[settled.clone()]);
            assert!(
                (after - before).abs() < 3.0,
                "{engine} {quality:?} voice: {before} to {after} dB"
            );
        }
    }
}

#[test]
fn a_voice_over_typing_comes_out_aligned_and_closer_to_the_voice() {
    let (speech, typing) = (voice(SECONDS), clicks(SECONDS));
    let mixed: Vec<f32> = speech.iter().zip(&typing).map(|(a, b)| a + b).collect();
    for (quality, hop) in [
        (NoiseQuality::Standard, STANDARD_HOP),
        (NoiseQuality::Advanced, ADVANCED_HOP),
    ] {
        let delay = FFT - hop + priming(hop);
        let error = |signal: &[f32]| -> Vec<f32> {
            (48_000..signal.len())
                .map(|index| signal[index] - speech[index - delay])
                .collect()
        };
        let delayed: Vec<f32> = std::iter::repeat_n(0.0, delay)
            .chain(mixed.iter().copied())
            .collect();
        let before = level_db(&error(&delayed[..mixed.len()]));
        for load in ENGINES {
            let after = level_db(&error(&run(load, quality, &mixed)));
            assert!(
                after < before - 6.0,
                "{quality:?} error against the voice: {before} to {after} dB"
            );
        }
    }
}

#[test]
fn silence_stays_silent_and_basic_has_no_model() {
    assert!(Denoiser::new(NoiseQuality::Basic).expect("basic").is_none());
    for load in ENGINES {
        assert!(
            Denoiser::with(NoiseQuality::Basic, load)
                .expect("basic")
                .is_none()
        );
        for quality in MODELS {
            let output = run(load, quality, &vec![0.0; 48_000]);
            assert!(output.iter().all(|sample| sample.abs() < 1e-4));
        }
    }
}

#[test]
fn the_int8_engine_runs_where_the_cpu_supports_it() {
    let supported = coroom_denoise::Tier::best().is_some();
    for quality in MODELS {
        let engine = denoiser(Backend::load, quality).engine();
        assert_eq!(engine != "tract", supported, "{quality:?} ran on {engine}");
        assert_eq!(denoiser(Backend::tract, quality).engine(), "tract");
    }
}

#[test]
fn every_model_runs_faster_than_real_time() {
    let input = hiss(SECONDS);
    for load in ENGINES {
        for quality in MODELS {
            let mut denoiser = denoiser(load, quality);
            let engine = denoiser.engine();
            let mut output = input.clone();
            let start = std::time::Instant::now();
            for frame in output.chunks_mut(SAMPLES_PER_CHANNEL) {
                denoiser.process(frame).expect("process");
            }
            let took = start.elapsed();
            coroom_testkit::timing_assert!(
                took < std::time::Duration::from_secs(SECONDS as u64),
                "{engine} {quality:?}: {SECONDS} s of voice took {took:?}"
            );
        }
    }
}
