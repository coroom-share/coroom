use std::borrow::Cow;

use super::raster::Raster;

pub(super) type Kernel = (f64, fn(f32) -> f32);

pub(super) const SHARP: Kernel = (2.0, catmull_rom);

pub(super) const SOFT: Kernel = (1.0, triangle);

pub(super) const BLURRED: Kernel = (2.0, spline);

fn catmull_rom(x: f32) -> f32 {
    match x.abs() {
        x if x < 1.0 => (1.5 * x - 2.5) * x * x + 1.0,
        x if x < 2.0 => ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0,
        _ => 0.0,
    }
}

fn triangle(x: f32) -> f32 {
    (1.0 - x.abs()).max(0.0)
}

fn spline(x: f32) -> f32 {
    match x.abs() {
        x if x < 1.0 => (0.5 * x - 1.0) * x * x + 2.0 / 3.0,
        x if x < 2.0 => (2.0 - x).powi(3) / 6.0,
        _ => 0.0,
    }
}

struct Span {
    first: usize,
    weights: Vec<f32>,
}

impl Span {
    fn end(&self) -> usize {
        self.first + self.weights.len()
    }
}

fn spans(input: u32, output: u32, (radius, weight): Kernel) -> Vec<Span> {
    let ratio = f64::from(input) / f64::from(output);
    let stretch = ratio.max(1.0);
    let span = |index: u32| {
        let centre = (f64::from(index) + 0.5) * ratio;
        let first = (centre - radius * stretch).max(0.0) as usize;
        let end = ((centre + radius * stretch).ceil() as usize).min(input as usize);
        let raw: Vec<f32> = (first..end)
            .map(|at| weight(((at as f64 + 0.5 - centre) / stretch) as f32))
            .collect();
        let total: f32 = raw.iter().sum();
        Span {
            first,
            weights: raw.iter().map(|weight| weight / total).collect(),
        }
    };
    (0..output).map(span).collect()
}

pub(super) fn resize(
    source: &Raster<'_>,
    width: u32,
    height: u32,
    kernel: Kernel,
) -> Raster<'static> {
    let across = spans(source.width, width, kernel);
    let down = spans(source.height, height, kernel);
    let data = if source.alpha {
        blend::<4>(&source.data, source.width, &across, &down)
    } else {
        blend::<3>(&source.data, source.width, &across, &down)
    };
    Raster {
        width,
        height,
        alpha: source.alpha,
        data: Cow::Owned(data),
    }
}

fn blend<const N: usize>(data: &[u8], width: u32, across: &[Span], down: &[Span]) -> Vec<u8> {
    let (pixels, _) = data.as_chunks::<N>();
    let mut source = pixels.chunks_exact(width as usize);
    let depth = down.iter().map(|span| span.weights.len()).max();
    let mut rows = vec![vec![[0.0; N]; across.len()]; depth.unwrap_or(1)];
    let depth = rows.len();
    let mut lifted = vec![[0.0; N]; width as usize];
    let mut sums = vec![[0.0; N]; across.len()];
    let mut read = 0;
    let mut out = Vec::with_capacity(across.len() * down.len() * N);
    for span in down {
        for (at, row) in (read..span.end()).zip(&mut source) {
            lift(row, &mut lifted);
            for (sum, span) in rows[at % depth].iter_mut().zip(across) {
                *sum = weighted(&lifted[span.first..], &span.weights);
            }
        }
        read = read.max(span.end());
        sums.fill([0.0; N]);
        for (at, weight) in (span.first..).zip(&span.weights) {
            for (sum, pixel) in sums.iter_mut().zip(&rows[at % depth]) {
                add(sum, pixel, *weight);
            }
        }
        out.extend(sums.iter().flat_map(settle));
    }
    out
}

fn lift<const N: usize>(row: &[[u8; N]], out: &mut [[f32; N]]) {
    for (pixel, out) in row.iter().zip(out) {
        *out = pixel.map(f32::from);
        if N == 4 {
            let alpha = out[N - 1];
            *out = out.map(|value| value * alpha);
            out[N - 1] = alpha;
        }
    }
}

fn add<const N: usize>(sum: &mut [f32; N], pixel: &[f32; N], weight: f32) {
    for (sum, value) in sum.iter_mut().zip(pixel) {
        *sum += value * weight;
    }
}

fn weighted<const N: usize>(pixels: &[[f32; N]], weights: &[f32]) -> [f32; N] {
    let mut sum = [0.0; N];
    for (pixel, weight) in pixels.iter().zip(weights) {
        add(&mut sum, pixel, *weight);
    }
    sum
}

fn settle<const N: usize>(sum: &[f32; N]) -> [u8; N] {
    let alpha = if N == 4 { sum[N - 1] } else { 1.0 };
    if alpha < 0.5 {
        return [0; N];
    }
    let mut out = sum.map(|value| (value / alpha + 0.5) as u8);
    if N == 4 {
        out[N - 1] = (alpha + 0.5) as u8;
    }
    out
}
