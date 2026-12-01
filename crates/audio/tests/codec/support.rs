use coroom_audio::codec::{MAX_PACKET, OpusDecoder, OpusEncoder, Profile};

pub fn tone(freq: f64, amplitude: f64, channels: usize, start: usize, len: usize) -> Vec<i16> {
    let mut out = Vec::with_capacity(len * channels);
    for n in start..start + len {
        let v = (2.0 * std::f64::consts::PI * freq * n as f64 / 48_000.0).sin() * amplitude;
        for _ in 0..channels {
            out.push((v * 32_767.0) as i16);
        }
    }
    out
}

pub fn encode_decode(profile: Profile, input: &[i16]) -> Vec<i16> {
    let mut encoder = OpusEncoder::new(profile).expect("encoder");
    let mut decoder = OpusDecoder::new(profile).expect("decoder");
    let frame = profile.format().samples_per_frame();
    let mut packet = [0u8; MAX_PACKET];
    let mut out = vec![0i16; frame];
    let mut decoded = Vec::with_capacity(input.len());
    for chunk in input.chunks_exact(frame) {
        let len = encoder.encode(chunk, &mut packet).expect("encode");
        let n = decoder
            .decode(Some(&packet[..len]), &mut out)
            .expect("decode");
        assert_eq!(n, frame);
        decoded.extend_from_slice(&out);
    }
    decoded
}

pub fn best_delay(input: &[i16], output: &[i16], channels: usize, max: usize) -> usize {
    let a: Vec<f64> = input
        .iter()
        .step_by(channels)
        .map(|s| f64::from(*s))
        .collect();
    let b: Vec<f64> = output
        .iter()
        .step_by(channels)
        .map(|s| f64::from(*s))
        .collect();
    let window = 9_600.min(a.len().saturating_sub(max));
    let base = 4_800;
    (0..max)
        .max_by(|x, y| {
            let corr =
                |d: usize| -> f64 { (base..base + window).map(|i| a[i] * b[i + d]).sum::<f64>() };
            corr(*x).total_cmp(&corr(*y))
        })
        .unwrap_or(0)
}

pub fn snr_db(input: &[i16], output: &[i16], channels: usize, delay: usize) -> f64 {
    let skip = 4_800 * channels;
    let mut signal = 0.0;
    let mut noise = 0.0;
    for i in skip..input.len() - delay * channels {
        let x = f64::from(input[i]);
        let y = f64::from(output[i + delay * channels]);
        signal += x * x;
        noise += (x - y) * (x - y);
    }
    10.0 * (signal / noise.max(1e-9)).log10()
}

pub fn noise(channels: usize, len: usize) -> Vec<i16> {
    let mut seed = 12_345u64;
    let mut out = Vec::with_capacity(len * channels);
    for _ in 0..len {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let v = ((seed >> 49) as i64 - 16_384) as i16;
        for _ in 0..channels {
            out.push(v);
        }
    }
    out
}
