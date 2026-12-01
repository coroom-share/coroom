use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use coroom_ui::sound::Cue;

use super::tones;

pub const HOVER_GAP: Duration = Duration::from_millis(50);

const IDLE_CLOSE: Duration = Duration::from_secs(2);

struct Shared {
    gain: AtomicU32,
    muted: AtomicBool,
    device: Mutex<Option<String>>,
    last_hover: Mutex<Option<Instant>>,
    cache: Mutex<HashMap<CueKey, Arc<[f32]>>>,
    queue: Mutex<Sender<Request>>,
}

struct Request {
    samples: Vec<f32>,
    device: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum CueKey {
    Hover(u8),
    Other(u8),
}

impl CueKey {
    fn of(cue: Cue) -> (Self, Cue) {
        match cue {
            Cue::Hover { x } => {
                let step = (x.clamp(0.0, 1.0) * 7.0).round() as u8;
                (
                    CueKey::Hover(step),
                    Cue::Hover {
                        x: f32::from(step) / 7.0,
                    },
                )
            }
            Cue::Press => (CueKey::Other(0), cue),
            Cue::Confirm => (CueKey::Other(1), cue),
            Cue::Toggle(true) => (CueKey::Other(2), cue),
            Cue::Toggle(false) => (CueKey::Other(3), cue),
            Cue::Open => (CueKey::Other(4), cue),
            Cue::Close => (CueKey::Other(5), cue),
            Cue::Navigate => (CueKey::Other(6), cue),
            Cue::Copied => (CueKey::Other(7), cue),
            Cue::Error => (CueKey::Other(8), cue),
        }
    }
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

pub fn install() {
    let shared = SHARED.get_or_init(|| {
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("coroom-ui-sound".into())
            .spawn(move || run(receiver));
        if let Err(err) = spawned {
            tracing::debug!(error = %err, "no thread for the UI sounds");
        }
        Arc::new(Shared {
            gain: AtomicU32::new(0f32.to_bits()),
            muted: AtomicBool::new(false),
            device: Mutex::new(None),
            last_hover: Mutex::new(None),
            cache: Mutex::new(HashMap::new()),
            queue: Mutex::new(sender),
        })
    });
    let shared = Arc::clone(shared);
    coroom_ui::sound::set_player(Some(Arc::new(move |cue| play(&shared, cue))));
}

pub fn configure(gain: f32, device: Option<&str>) {
    let Some(shared) = SHARED.get() else {
        return;
    };
    shared.gain.store(gain.to_bits(), Ordering::Relaxed);
    if let Ok(mut current) = shared.device.lock()
        && current.as_deref() != device
    {
        *current = device.map(str::to_owned);
    }
}

pub fn set_muted(muted: bool) {
    if let Some(shared) = SHARED.get() {
        shared.muted.store(muted, Ordering::Relaxed);
    }
}

pub fn preview(cue: Cue, gain: f32, device: Option<&str>) {
    if let Some(shared) = SHARED.get() {
        enqueue(shared, cue, gain, device.map(str::to_owned));
    }
}

fn play(shared: &Shared, cue: Cue) {
    let gain = f32::from_bits(shared.gain.load(Ordering::Relaxed));
    if gain <= 0.0 || shared.muted.load(Ordering::Relaxed) {
        return;
    }
    if let Cue::Hover { .. } = cue {
        let Ok(mut last) = shared.last_hover.lock() else {
            return;
        };
        let now = Instant::now();
        if last.is_some_and(|at| now.saturating_duration_since(at) < HOVER_GAP) {
            return;
        }
        *last = Some(now);
    }
    let device = shared.device.lock().ok().and_then(|device| device.clone());
    enqueue(shared, cue, gain, device);
}

fn enqueue(shared: &Shared, cue: Cue, gain: f32, device: Option<String>) {
    let (key, cue) = CueKey::of(cue);
    let samples = {
        let Ok(mut cache) = shared.cache.lock() else {
            return;
        };
        Arc::clone(
            cache
                .entry(key)
                .or_insert_with(|| tones::cue_samples(cue).into()),
        )
    };
    let request = Request {
        samples: samples.iter().map(|sample| sample * gain).collect(),
        device,
    };
    if let Ok(queue) = shared.queue.lock() {
        let _ = queue.send(request);
    }
}

#[cfg(test)]
mod tests;

mod mixer;
use mixer::*;
