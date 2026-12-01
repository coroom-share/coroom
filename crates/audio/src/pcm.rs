pub fn i16_to_f32(input: &[i16], output: &mut [f32]) {
    for (out, sample) in output.iter_mut().zip(input) {
        *out = f32::from(*sample) / 32_768.0;
    }
}

pub fn f32_to_i16(input: &[f32], output: &mut [i16]) {
    for (out, sample) in output.iter_mut().zip(input) {
        *out = (sample * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16;
    }
}

pub fn rms_dbfs(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return -120.0;
    }
    let energy: f64 = samples
        .iter()
        .map(|s| {
            let v = f64::from(*s) / 32_768.0;
            v * v
        })
        .sum::<f64>()
        / samples.len() as f64;
    if energy <= 1e-12 {
        -120.0
    } else {
        (10.0 * energy.log10()) as f32
    }
}
