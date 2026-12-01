use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use coroom_audio::{AudioConfig, AudioSink, MAX_FRAME_SAMPLES, Render};
use tracing::debug;

use super::super::{Core, lock};
use super::housekeeper::Housekeeper;
use super::play::{lose_speaker, swap_speaker};
use super::playout::Playout;
use super::{AudioIssue, DEAD_DEVICE_POLL, PULL_WATCH, realtime, report};

fn start(core: &Core, started: Result<(), coroom_audio::AudioError>) -> bool {
    match started {
        Ok(()) => true,
        Err(err) => {
            report(core, AudioIssue::SpeakerUnavailable(err));
            false
        }
    }
}

pub(super) fn play_pull(
    core: &Core,
    sink: &mut Box<dyn AudioSink>,
    config: &AudioConfig,
    playout: Playout,
    mut housekeeper: Housekeeper,
    closed: &AtomicBool,
) {
    let playout = Arc::new(Mutex::new(playout));
    let render = || -> Render {
        let device = Arc::clone(&playout);
        Box::new(move |out, played_at| {
            let mut playout = lock(&device);
            let decided = Instant::now();
            if playout.fill(out, decided) {
                playout.played(out, decided, played_at);
            } else {
                out.fill(0);
            }
        })
    };
    let mut live = start(core, sink.start_pull(config, render()));
    debug!(output = %sink.describe(), "on-demand audio playback");
    while !core.shared.stopping() && !closed.load(Ordering::Acquire) {
        swap_speaker(core, &housekeeper.control, sink, &mut live, |next| {
            next.start_pull(config, render())
        });
        if live && let Err(err) = sink.check() {
            lose_speaker(core, &housekeeper.control, sink.as_mut(), &mut live, err);
        }
        if !live {
            lock(&playout).discard();
        }
        housekeeper.device.store(sink.device_counters());
        housekeeper.tick();
        std::thread::sleep(PULL_WATCH);
    }
    housekeeper.device.store(sink.device_counters());
    sink.stop();
    housekeeper.finish(&lock(&playout));
}

pub(super) fn play_push(
    core: &Core,
    sink: &mut Box<dyn AudioSink>,
    config: &AudioConfig,
    mut playout: Playout,
    mut housekeeper: Housekeeper,
    frame_len: usize,
) {
    let mut live = start(core, sink.start(config));
    debug!(output = %sink.describe(), "audio playback");
    let device = Arc::clone(&housekeeper.device);
    let control = housekeeper.control.clone();
    let done_flag = AtomicBool::new(false);
    let done = &done_flag;
    std::thread::scope(|scope| {
        let stats = std::thread::Builder::new()
            .name("audio-stats".into())
            .spawn_scoped(scope, move || {
                while !done.load(Ordering::Acquire) {
                    housekeeper.tick();
                    std::thread::sleep(PULL_WATCH);
                }
                housekeeper
            });
        let mut stats = match stats {
            Ok(handle) => Some(handle),
            Err(err) => {
                tracing::warn!(error = %err, "no audio counters");
                None
            }
        };
        realtime("audio-play");
        let mut out = [0i16; MAX_FRAME_SAMPLES];
        while !core.shared.stopping() {
            swap_speaker(core, &control, sink, &mut live, |next| next.start(config));
            if !live {
                if !playout.discard() {
                    break;
                }
                std::thread::sleep(DEAD_DEVICE_POLL);
                continue;
            }
            if let Err(err) = sink.wait_ready() {
                lose_speaker(core, &control, sink.as_mut(), &mut live, err);
                continue;
            }
            let decided = Instant::now();
            if !playout.fill(&mut out[..frame_len], decided) {
                break;
            }
            let played = match sink.write(&out[..frame_len]) {
                Ok(played) => played,
                Err(err) => {
                    lose_speaker(core, &control, sink.as_mut(), &mut live, err);
                    continue;
                }
            };
            device.store(sink.device_counters());
            playout.played(&out[..frame_len], decided, played.played_at_estimate);
        }
        device.store(sink.device_counters());
        done.store(true, Ordering::Release);
        if let Some(mut housekeeper) = stats.take().and_then(|handle| handle.join().ok()) {
            housekeeper.finish(&playout);
        }
    });
    sink.stop();
}
