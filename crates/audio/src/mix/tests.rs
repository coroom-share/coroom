use super::*;

fn tone(freq: f64, amplitude: f64, start: usize) -> Vec<i16> {
    (start..start + SAMPLES_PER_CHANNEL)
        .map(|n| {
            ((2.0 * std::f64::consts::PI * freq * n as f64 / 48_000.0).sin() * amplitude * 32_767.0)
                .round() as i16
        })
        .collect()
}

fn magnitude_at(samples: &[i16], freq: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, s) in samples.iter().enumerate() {
        let phase = 2.0 * std::f64::consts::PI * freq * n as f64 / 48_000.0;
        re += f64::from(*s) * phase.cos();
        im += f64::from(*s) * phase.sin();
    }
    (re * re + im * im).sqrt() / samples.len() as f64
}

fn longest_run_at_full_scale(samples: &[i16]) -> usize {
    let (mut longest, mut run) = (0, 0);
    for s in samples {
        if s.unsigned_abs() >= 32_767 {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

#[test]
fn a_single_source_passes_bit_exact_even_at_full_scale() {
    let mut mixer = Mixer::new(1);
    let mut out = [0i16; SAMPLES_PER_CHANNEL];
    for frame in 0..50 {
        let mut input = tone(997.0, 1.0, frame * SAMPLES_PER_CHANNEL);
        input[0] = i16::MIN;
        input[1] = i16::MAX;
        mixer.begin();
        mixer.add(1, &input, 1);
        mixer.finish(&mut out);
        assert_eq!(out.as_slice(), input.as_slice(), "frame {frame}");
    }
    assert_eq!(mixer.limiter_gain(), 1.0, "the limiter did not act");

    let mut mixer = Mixer::new(2);
    let mut out = [0i16; MAX_FRAME_SAMPLES];
    let mut state = 0x2545_f491_u32;
    for frame in 0..50 {
        let input: Vec<i16> = (0..MAX_FRAME_SAMPLES)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 16) as u16 as i16
            })
            .collect();
        mixer.begin();
        mixer.add(1, &input, 2);
        mixer.finish(&mut out);
        assert_eq!(out.as_slice(), input.as_slice(), "frame {frame}");
    }
}

#[test]
fn two_loud_sources_sum_without_hard_clipping() {
    let mut mixer = Mixer::new(1);
    let mut out = [0i16; SAMPLES_PER_CHANNEL];
    let mut all = Vec::new();
    for frame in 0..20 {
        let a = tone(400.0, 0.8, frame * SAMPLES_PER_CHANNEL);
        let b = tone(1000.0, 0.8, frame * SAMPLES_PER_CHANNEL);
        mixer.begin();
        mixer.add(1, &a, 1);
        mixer.add(2, &b, 1);
        assert_eq!(mixer.added(), 2);
        mixer.finish(&mut out);
        all.extend_from_slice(&out);
    }
    let peak = all.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    let run = longest_run_at_full_scale(&all);
    println!("peak {peak}, longest run at the limit {run}");
    assert!(peak > 30_000, "the mix uses full scale: {peak}");
    assert!(
        run <= 2,
        "hard clipping: {run} samples in a row at the limit"
    );
    assert!(mixer.limiter_gain() < 1.0, "the limiter acts");
    let (ma, mb) = (magnitude_at(&all, 400.0), magnitude_at(&all, 1000.0));
    assert!(ma > 5_000.0 && mb > 5_000.0, "{ma} {mb}");
    assert!((ma / mb - 1.0).abs() < 0.05, "{ma} {mb}");
}

#[test]
fn the_limiter_lets_go_and_the_mix_is_exact_again() {
    let mut mixer = Mixer::new(2);
    let mut out = [0i16; MAX_FRAME_SAMPLES];
    let loud = [30_000i16; MAX_FRAME_SAMPLES];
    for _ in 0..5 {
        mixer.begin();
        mixer.add(1, &loud, 2);
        mixer.add(2, &loud, 2);
        mixer.finish(&mut out);
        assert!(out.iter().all(|s| *s > 30_000), "{:?}", &out[..4]);
    }
    assert!(mixer.limiter_gain() < 0.6, "{}", mixer.limiter_gain());
    let quiet: Vec<i16> = tone(440.0, 0.5, 0).iter().flat_map(|s| [*s, -*s]).collect();
    let frames = RELEASE_MS / crate::FRAME_DURATION_MS + 1;
    let mut last = Vec::new();
    for _ in 0..frames {
        mixer.begin();
        mixer.add(1, &quiet, 2);
        mixer.finish(&mut out);
        assert!(
            out.iter()
                .zip(&quiet)
                .all(|(o, q)| o.unsigned_abs() <= q.unsigned_abs()),
            "the release does not rise above the input"
        );
        last = out.to_vec();
    }
    assert_eq!(mixer.limiter_gain(), 1.0);
    assert_eq!(last, quiet, "transparent again");
}

#[test]
fn gains_upmix_and_downmix() {
    let mut mixer = Mixer::new(2);
    let mono = [1000i16; SAMPLES_PER_CHANNEL];
    mixer.set_gain(7, 0.5);
    mixer.begin();
    mixer.add(7, &mono, 1);
    let mut out = [0i16; MAX_FRAME_SAMPLES];
    mixer.finish(&mut out);
    assert!(out.iter().all(|s| *s == 500), "{:?}", &out[..4]);
    mixer.set_gain(7, 0.0);
    mixer.begin();
    mixer.add(7, &mono, 1);
    assert_eq!(mixer.added(), 0, "muted");
    assert_eq!(mixer.gain(9), 1.0);

    let mut mono_out = Mixer::new(1);
    let stereo = [2000i16; MAX_FRAME_SAMPLES];
    mono_out.begin();
    mono_out.add(1, &stereo, 2);
    let mut out = [0i16; SAMPLES_PER_CHANNEL];
    mono_out.finish(&mut out);
    assert!(out.iter().all(|s| *s == 2000));
}

#[test]
fn a_gain_above_one_is_limited_not_clipped() {
    let mut mixer = Mixer::new(1);
    mixer.set_gain(1, 2.0);
    let mut out = [0i16; SAMPLES_PER_CHANNEL];
    let mut all = Vec::new();
    for frame in 0..10 {
        mixer.begin();
        mixer.add(1, &tone(300.0, 0.9, frame * SAMPLES_PER_CHANNEL), 1);
        mixer.finish(&mut out);
        all.extend_from_slice(&out);
    }
    assert!(longest_run_at_full_scale(&all) <= 2);
    let peak = all.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
    assert!(peak > 30_000, "{peak}");
}
