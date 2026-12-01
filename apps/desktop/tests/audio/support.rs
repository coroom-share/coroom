use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use coroom_session::audio::synthetic::Recording;
use coroom_session::latency::{AudioSummary, LatencySummary};
use coroom_session::remote::RemoteSession;

pub const FPS: u32 = 30;
pub const GAME_SECONDS: u64 = 5;
pub const GAME_HZ: f64 = 440.0;
pub const HOST_VOICE_HZ: f64 = 550.0;
pub const GUEST_VOICE_HZ: f64 = 660.0;
pub const SILENCE_DBFS: f32 = -40.0;
pub const LIMIT: Duration = Duration::from_secs(60);
pub const WAIT: Duration = Duration::from_secs(30);
pub const HEARD: f64 = 0.1;
pub const ABSENT: f64 = 0.01;

static SERIAL: Mutex<()> = Mutex::new(());

pub fn serial() -> MutexGuard<'static, ()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn wait_until(what: &str, limit: Duration, condition: impl FnMut() -> bool) {
    poll_until(what, limit, Duration::from_millis(20), condition);
}

pub fn poll_until(
    what: &str,
    limit: Duration,
    period: Duration,
    mut condition: impl FnMut() -> bool,
) {
    let deadline = Instant::now() + limit;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for: {what}");
        std::thread::sleep(period);
    }
}

pub fn room_code(host: &RemoteSession) -> String {
    let mut code = None;
    wait_until("the room", Duration::from_secs(10), || {
        assert!(
            !host.is_finished(),
            "the host ended: {:?}",
            host.end_reason()
        );
        code = host.room_code();
        code.is_some()
    });
    code.expect("code")
}

pub fn audio(summary: &LatencySummary) -> AudioSummary {
    summary
        .audio
        .clone()
        .unwrap_or_else(|| panic!("no audio:\n{summary}"))
}

pub fn tone_level(recording: &Recording, freq: f64, seconds: f64) -> f64 {
    let channels = usize::from(recording.channels.max(1));
    let samples: Vec<f64> = recording
        .samples
        .iter()
        .step_by(channels)
        .map(|s| f64::from(*s) / 32_768.0)
        .collect();
    let len = ((seconds * 48_000.0) as usize).min(samples.len());
    let mut levels: Vec<f64> = samples[samples.len() - len..]
        .as_chunks::<4_800>()
        .0
        .iter()
        .map(|block| {
            let (mut re, mut im) = (0.0, 0.0);
            for (n, v) in block.iter().enumerate() {
                let phase = 2.0 * std::f64::consts::PI * freq * n as f64 / 48_000.0;
                re += v * phase.cos();
                im += v * phase.sin();
            }
            2.0 * (re * re + im * im).sqrt() / block.len() as f64
        })
        .collect();
    levels.sort_by(f64::total_cmp);
    levels.get(levels.len() / 2).copied().unwrap_or(0.0)
}

pub fn print_audio(who: &str, summary: &LatencySummary) {
    match &summary.audio {
        Some(audio) => println!("--- {who} ---\n{audio}"),
        None => println!("--- {who} --- no audio"),
    }
}
