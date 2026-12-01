use crate::process::Sample;

pub const MAX_GROWTH_8H: f64 = 64.0 * 1024.0 * 1024.0;

pub fn regression(points: &[(f64, f64)]) -> (f64, f64) {
    let n = points.len() as f64;
    let mean_x = points.iter().map(|(x, _)| x).sum::<f64>() / n;
    let mean_y = points.iter().map(|(_, y)| y).sum::<f64>() / n;
    let sxx: f64 = points.iter().map(|(x, _)| (x - mean_x).powi(2)).sum();
    let sxy: f64 = points
        .iter()
        .map(|(x, y)| (x - mean_x) * (y - mean_y))
        .sum();
    let slope = sxy / sxx;
    let intercept = mean_y - slope * mean_x;
    let residual: f64 = points
        .iter()
        .map(|(x, y)| (y - (intercept + slope * x)).powi(2))
        .sum();
    let se = (residual / (n - 2.0).max(1.0) / sxx).sqrt();
    (slope, se)
}

pub fn verdict(minutes: u64, samples: &[Sample]) {
    let window = &samples[samples.len() / 3..];
    let points: Vec<(f64, f64)> = window
        .iter()
        .map(|sample| (sample.minute, sample.rss_bytes as f64))
        .collect();
    let (slope, se) = regression(&points);
    let t = if se > 0.0 {
        slope / se
    } else {
        f64::INFINITY * slope.signum()
    };
    let growth_8h = slope * 480.0;
    let first = window.first().expect("window");
    let last = window.last().expect("window");
    println!(
        "\nSummary ({minutes} min, {} samples; window of the last 2/3: {} samples):\n\
         - memory: {:.1} → {:.1} MiB, slope {:+.1} KiB/min (t = {t:.2}), 8 h projection \
         {:+.1} MiB\n- descriptors: {} → {} (max {})\n- threads: {} → {} (max {})",
        samples.len(),
        window.len(),
        first.rss_bytes as f64 / 1_048_576.0,
        last.rss_bytes as f64 / 1_048_576.0,
        slope / 1024.0,
        growth_8h / 1_048_576.0,
        first.fds,
        last.fds,
        samples.iter().map(|s| s.fds).max().unwrap_or(0),
        first.threads,
        last.threads,
        samples.iter().map(|s| s.threads).max().unwrap_or(0),
    );
    assert!(
        !(t > 3.0 && growth_8h > MAX_GROWTH_8H),
        "memory grows {:+.1} KiB/min (t = {t:.2}): {:+.1} MiB in 8 h",
        slope / 1024.0,
        growth_8h / 1_048_576.0
    );
    assert!(
        last.fds <= first.fds + 2,
        "descriptors grow: {} → {}",
        first.fds,
        last.fds
    );
    assert!(
        last.threads <= first.threads + 1,
        "threads grow: {} → {}",
        first.threads,
        last.threads
    );
}
