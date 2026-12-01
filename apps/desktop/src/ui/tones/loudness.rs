use super::*;

pub(crate) fn render(voices: &[Voice]) -> Vec<f64> {
    let rate = f64::from(RATE);
    let seconds = voices
        .iter()
        .map(|voice| voice.start + voice.length)
        .fold(0.0, f64::max)
        .min(MAX_SECONDS);
    let mut out = vec![0.0; (seconds * rate).round() as usize];
    for voice in voices {
        voice.render_into(&mut out);
    }
    let fade = (EDGE_FADE * rate) as usize;
    let len = out.len();
    for index in 0..fade.min(len) {
        let ramp = 0.5 - 0.5 * (PI * index as f64 / fade as f64).cos();
        out[index] *= ramp;
        out[len - 1 - index] *= ramp;
    }
    if let Some(last) = out.last_mut() {
        *last = 0.0;
    }
    out
}

pub(crate) fn normalize(samples: Vec<f64>) -> Vec<f32> {
    let loudness = max_momentary_loudness(&samples);
    let mut gain = if loudness.is_finite() {
        10f64.powf((TARGET_LOUDNESS - loudness) / 20.0)
    } else {
        0.0
    };
    let peak = samples.iter().fold(0.0f64, |peak, s| peak.max(s.abs()));
    if peak * gain > PEAK {
        gain = PEAK / peak;
    }
    samples.iter().map(|s| (s * gain) as f32).collect()
}

pub fn max_momentary_loudness(samples: &[f64]) -> f64 {
    let weighted = k_weight(samples);
    let window = (f64::from(RATE) * 0.1) as usize;
    let hop = (f64::from(RATE) * 0.01) as usize;
    let squares: Vec<f64> = weighted.iter().map(|s| s * s).collect();
    let mut best = 0.0f64;
    let mut start = 0;
    loop {
        let end = (start + window).min(squares.len());
        if end <= start {
            break;
        }
        let energy: f64 = squares[start..end].iter().sum::<f64>() / window as f64;
        best = best.max(energy);
        if end == squares.len() {
            break;
        }
        start += hop;
    }
    -0.691 + 10.0 * best.log10()
}

pub(crate) fn k_weight(samples: &[f64]) -> Vec<f64> {
    let shelf = Biquad {
        b: [
            1.535_124_859_586_97,
            -2.691_696_189_406_38,
            1.198_392_810_852_85,
        ],
        a: [-1.690_659_293_182_41, 0.732_480_774_215_85],
    };
    let high_pass = Biquad {
        b: [1.0, -2.0, 1.0],
        a: [-1.990_047_454_833_98, 0.990_072_250_366_21],
    };
    high_pass.run(&shelf.run(samples))
}

pub(crate) struct Biquad {
    pub(crate) b: [f64; 3],
    pub(crate) a: [f64; 2],
}

impl Biquad {
    fn run(&self, input: &[f64]) -> Vec<f64> {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        input
            .iter()
            .map(|&x| {
                let y = self.b[0] * x + self.b[1] * x1 + self.b[2] * x2
                    - self.a[0] * y1
                    - self.a[1] * y2;
                (x2, x1, y2, y1) = (x1, x, y1, y);
                y
            })
            .collect()
    }
}
