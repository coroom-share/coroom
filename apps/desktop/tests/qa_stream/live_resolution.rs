use std::time::Duration;

use coroom_session::Session;
use coroom_session::codec::{Backend, DecoderBackend, DecoderSet, EncoderSet};
use coroom_session::remote::VideoChange;

use crate::common::TestServer;
use crate::resolution_steps::{STEPS, burst, invalid};
use crate::sessions::{guest, host, room_code};
use crate::watch::{Seen, advance, assert_none, check, line};

fn measure_fps(seen: &Seen) -> f64 {
    let before = seen.frames();
    std::thread::sleep(Duration::from_secs(2));
    (seen.frames() - before) as f64 / 2.0
}

pub fn run() {
    let server = TestServer::start();
    let encoder = match std::env::var("QA_ENCODER").as_deref() {
        Ok("nvenc") => Some(Backend::Nvenc),
        Ok("software") => Some(Backend::Software),
        _ => None,
    };
    let decoder = match std::env::var("QA_DECODER").as_deref() {
        Ok("vulkan") => Some(DecoderBackend::Vulkan),
        Ok("nvdec") => Some(DecoderBackend::Nvdec),
        Ok("software") => Some(DecoderBackend::Software),
        _ => None,
    };
    let encoders = EncoderSet::probe().only_backend(encoder);
    let mut host = host(server.config(), 2560, 1440, 60, encoders);
    let code = room_code(&host).expect("room");
    let seen = Seen::default();
    let decoders = DecoderSet::probe().only_backend(decoder);
    let mut viewer = guest(server.config(), &code, None, decoders, &seen);
    let mut failures: Vec<String> = Vec::new();
    let limit = Duration::from_secs(20);
    check(
        &mut failures,
        "start 2560×1440@60",
        advance(&host, &viewer, &seen, 60, Some((2560, 1440)), limit),
    );
    for (what, max_size, fps, expect) in STEPS {
        let outcome = host
            .set_video(VideoChange {
                max_size,
                fps,
                ..VideoChange::default()
            })
            .map_err(|err| format!("set_video: {err}"))
            .and_then(|()| advance(&host, &viewer, &seen, 30, expect, Duration::from_secs(15)));
        let fps_seen = if outcome.is_ok() {
            measure_fps(&seen)
        } else {
            0.0
        };
        println!(
            "  {what}: guest sees {:?} at {fps_seen:.1} fps",
            seen.size()
        );
        check(&mut failures, what, outcome);
    }
    for (what, change) in invalid() {
        let result = host.set_video(change);
        println!("  {what}: {result:?}");
        if result.is_ok() {
            failures.push(format!("{what}: accepted"));
        }
    }
    check(
        &mut failures,
        "continues after the invalid values",
        advance(&host, &viewer, &seen, 60, None, Duration::from_secs(10)),
    );
    for i in 0..30u32 {
        if let Err(err) = host.set_video(burst(i)) {
            failures.push(format!("burst {i}: {err}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let settle = host.set_video(VideoChange {
        max_size: Some((1920, 1080)),
        fps: Some(60),
        ..VideoChange::default()
    });
    check(
        &mut failures,
        "after the burst, 1920×1080@60",
        settle
            .map_err(|err| err.to_string())
            .and_then(|()| advance(&host, &viewer, &seen, 120, Some((1920, 1080)), limit)),
    );
    println!(
        "  final: {:?} at {:.1} fps · {}",
        seen.size(),
        measure_fps(&seen),
        line(&viewer.summary())
    );
    viewer.close();
    host.close();
    assert_none(&failures, "failing steps");
}
