use super::*;

fn le_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn le_u16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn as_f64(samples: &[f32]) -> Vec<f64> {
    samples.iter().map(|s| f64::from(*s)).collect()
}

#[test]
fn keys_round_trip() {
    for tone in Builtin::ALL {
        assert_eq!(Builtin::from_key(tone.key()), Some(tone));
    }
    assert_eq!(Builtin::from_key("gong"), None);
}

#[test]
fn every_tone_is_short_soft_and_clean() {
    let rate = f64::from(RATE);
    let edge = (rate * 0.001) as usize;
    for tone in Builtin::ALL {
        let samples = tone.samples();
        let seconds = samples.len() as f64 / rate;
        assert!(
            (0.1..=MAX_SECONDS).contains(&seconds),
            "{tone:?}: {seconds} s"
        );
        assert!(samples.iter().all(|s| s.is_finite()), "{tone:?}");
        let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
        assert!(peak <= PEAK as f32 + 1e-6, "{tone:?} clips: {peak}");
        assert!(peak > 0.25, "{tone:?} is barely audible: {peak}");
        let mean = samples.iter().map(|s| f64::from(*s)).sum::<f64>() / samples.len() as f64;
        assert!(mean.abs() < 1e-4, "{tone:?} has DC: {mean}");
        assert!(samples[0].abs() < 1e-6, "{tone:?} starts at {}", samples[0]);
        assert_eq!(
            *samples.last().expect("samples"),
            0.0,
            "{tone:?} ends at zero"
        );
        let head = samples[..edge].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let tail = samples[samples.len() - edge..]
            .iter()
            .fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(head < 0.02 && tail < 0.02, "{tone:?}: {head} {tail}");
        let jump = samples
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(jump < 0.25, "{tone:?}: jump of {jump}");
    }
}

#[test]
fn tones_are_equally_loud() {
    for tone in Builtin::ALL {
        let loudness = max_momentary_loudness(&as_f64(&tone.samples()));
        assert!(
            (loudness - TARGET_LOUDNESS).abs() < 0.5,
            "{tone:?}: {loudness:.2} LUFS"
        );
    }
    let tone = as_f64(&Builtin::Rise.samples());
    let half: Vec<f64> = tone.iter().map(|s| s / 2.0).collect();
    let drop = max_momentary_loudness(&tone) - max_momentary_loudness(&half);
    assert!((drop - 6.02).abs() < 0.05, "{drop}");
    assert_eq!(max_momentary_loudness(&[0.0; 4800]), f64::NEG_INFINITY);
}

fn spectrogram(samples: &[f32]) -> Vec<f64> {
    let frame = (f64::from(RATE) * 0.03) as usize;
    let frames = (MAX_SECONDS / 0.03).ceil() as usize;
    let bands: Vec<f64> = (0..24)
        .map(|band| 300.0 * 20f64.powf(f64::from(band) / 23.0))
        .collect();
    let mut out = Vec::with_capacity(frames * bands.len());
    for index in 0..frames {
        let start = index * frame;
        for frequency in &bands {
            let (mut re, mut im) = (0.0, 0.0);
            for n in 0..frame {
                let x = samples.get(start + n).map_or(0.0, |s| f64::from(*s));
                let window = 0.5 - 0.5 * (2.0 * PI * n as f64 / frame as f64).cos();
                let phase = 2.0 * PI * frequency * n as f64 / f64::from(RATE);
                re += x * window * phase.cos();
                im -= x * window * phase.sin();
            }
            out.push((re * re + im * im).sqrt());
        }
    }
    out
}

#[test]
fn tones_are_clearly_distinct() {
    let features: Vec<(Builtin, Vec<f64>)> = Builtin::ALL
        .iter()
        .map(|tone| (*tone, spectrogram(&tone.samples())))
        .collect();
    let norm = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    for (i, (a, fa)) in features.iter().enumerate() {
        for (b, fb) in &features[i + 1..] {
            let dot: f64 = fa.iter().zip(fb).map(|(x, y)| x * y).sum();
            let similarity = dot / (norm(fa) * norm(fb));
            assert!(
                similarity < 0.8,
                "{a:?} and {b:?} are alike: {similarity:.3}"
            );
        }
    }
}

#[test]
fn tones_are_valid_wavs() {
    for tone in Builtin::ALL {
        let wav = tone.wav();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(le_u32(&wav, 4) as usize, wav.len() - 8);
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(le_u32(&wav, 16), 16, "PCM fmt");
        assert_eq!(le_u16(&wav, 20), 1, "PCM");
        assert_eq!(le_u16(&wav, 22), 1, "mono");
        assert_eq!(le_u32(&wav, 24), RATE);
        assert_eq!(le_u32(&wav, 28), RATE * 2);
        assert_eq!(le_u16(&wav, 32), 2);
        assert_eq!(le_u16(&wav, 34), 16);
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(le_u32(&wav, 40) as usize, tone.samples().len() * 2);
    }
    let stereo = wav_pcm16(RATE, 2, &[1, -1, 2, -2]);
    assert_eq!(le_u16(&stereo, 22), 2);
    assert_eq!(le_u32(&stereo, 28), RATE * 4);
    assert_eq!(le_u16(&stereo, 32), 4);
}

#[test]
fn tones_can_be_exported_for_listening() {
    let Some(dir) = std::env::var_os("COROOM_TONES_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("directory");
    for tone in Builtin::ALL {
        std::fs::write(dir.join(format!("{}.wav", tone.key())), tone.wav()).expect("write");
    }
}
