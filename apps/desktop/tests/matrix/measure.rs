use std::time::Duration;

use coroom_testkit::timing_assert;
use coroom_transport::lossy::LossyConfig;

use crate::common::{self, TestServer};
use crate::{FPS, session};

#[derive(Debug, Clone, Copy)]
struct Bounds {
    min_fps: f64,
    max_gap: Duration,
    max_av_p95_ms: f64,
}

fn bounds(profile: &str) -> Bounds {
    let ms = Duration::from_millis;
    match profile {
        "lan" | "good" => Bounds {
            min_fps: 28.5,
            max_gap: ms(250),
            max_av_p95_ms: 50.0,
        },
        "medium" | "bottleneck" => Bounds {
            min_fps: 27.0,
            max_gap: ms(400),
            max_av_p95_ms: 60.0,
        },
        _ => Bounds {
            min_fps: 25.5,
            max_gap: ms(650),
            max_av_p95_ms: 100.0,
        },
    }
}

#[derive(Debug, Clone)]
pub struct Row {
    profile: String,
    fps: f64,
    link_loss: f64,
    receiver_loss: f64,
    target_kbps: u32,
    gap: Duration,
    av_p95_ms: f64,
}

impl Row {
    pub fn markdown(&self) -> String {
        format!(
            "| {} | {:.1} | {:.1} % | {:.1} % | {} | {} | {:.1} |",
            self.profile,
            self.fps,
            self.link_loss,
            self.receiver_loss,
            self.target_kbps,
            self.gap.as_millis(),
            self.av_p95_ms
        )
    }
}

pub fn header() -> &'static str {
    "| Profile | fps | Link loss | Receiver loss | Target kbit/s | Max gap (ms) | \
     |A−V| p95 (ms) |\n|---|---:|---:|---:|---:|---:|---:|"
}

fn measure(
    server: &TestServer,
    profile: &str,
    seconds: u64,
    proxy: Option<LossyConfig>,
) -> (Row, u64, u64) {
    let (summary, fps, gap, link_loss) = session::run(server, profile, seconds, proxy);
    println!("--- {profile} ---\n{summary}");
    let link = summary.link.clone().expect("link summary");
    let av = summary
        .audio
        .as_ref()
        .and_then(|audio| audio.av)
        .unwrap_or_else(|| panic!("{profile}: no |A−V|\n{summary}"));
    let frames = u64::from(FPS) * seconds;
    let presented = summary.frames_presented.min(frames);
    let row = Row {
        profile: profile.to_owned(),
        fps,
        link_loss,
        receiver_loss: link.loss_percent,
        target_kbps: link.target_kbps,
        gap,
        av_p95_ms: av.p95_ms,
    };
    (row, presented, frames)
}

fn check(row: &Row, expected_loss: Option<f64>, presented: u64, frames: u64) -> Result<(), String> {
    if presented < frames {
        return Err(format!("{}: {presented} of {frames}", row.profile));
    }
    if let Some(expected) = expected_loss {
        let tolerance = (expected * 0.5).max(0.5);
        if (row.link_loss - expected).abs() > tolerance {
            return Err(format!(
                "{}: link loss {:.2} %, profile {expected} %",
                row.profile, row.link_loss
            ));
        }
    }
    Ok(())
}

fn check_timing(row: &Row) {
    let mut bounds = bounds(&row.profile);
    let factor = common::load_factor();
    bounds.max_gap = bounds.max_gap.mul_f64(factor);
    bounds.max_av_p95_ms *= factor;
    timing_assert!(
        row.fps >= bounds.min_fps,
        "{}: {:.1} fps, bound {:.1}",
        row.profile,
        row.fps,
        bounds.min_fps
    );
    timing_assert!(
        row.gap <= bounds.max_gap,
        "{}: gap of {:?}, bound {:?}",
        row.profile,
        row.gap,
        bounds.max_gap
    );
    timing_assert!(
        row.av_p95_ms <= bounds.max_av_p95_ms,
        "{}: |A−V| p95 {:.1} ms, bound {:.1} ms",
        row.profile,
        row.av_p95_ms,
        bounds.max_av_p95_ms
    );
}

pub fn measure_checked(
    server: &TestServer,
    profile: &str,
    seconds: u64,
    proxy: Option<LossyConfig>,
    expected_loss: Option<f64>,
) -> Row {
    let (row, presented, frames) = measure(server, profile, seconds, proxy);
    println!("{}", row.markdown());
    let row = match check(&row, expected_loss, presented, frames) {
        Ok(()) => row,
        Err(first) => {
            println!("{first}: repeating the `{profile}` session once");
            let (row, presented, frames) = measure(server, profile, seconds, proxy);
            println!("{}", row.markdown());
            if let Err(second) = check(&row, expected_loss, presented, frames) {
                panic!("{profile}: out of bounds twice: {first}; {second}");
            }
            row
        }
    };
    check_timing(&row);
    row
}
