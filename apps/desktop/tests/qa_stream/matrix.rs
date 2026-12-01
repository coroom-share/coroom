use std::time::Duration;

use coroom_session::Session;
use coroom_session::codec::DecoderSet;

use crate::common::TestServer;
use crate::sessions::{guest, room_code, try_host};
use crate::watch::{Seen, assert_none, line};

const CASES: [(u32, u32, u32); 18] = [
    (64, 64, 10),
    (320, 180, 15),
    (640, 360, 30),
    (1001, 701, 50),
    (1280, 720, 60),
    (1280, 720, 144),
    (1366, 768, 75),
    (1920, 1080, 24),
    (1920, 1080, 60),
    (1920, 1080, 120),
    (1920, 1080, 240),
    (2560, 1080, 100),
    (2560, 1440, 60),
    (2560, 1440, 165),
    (3440, 1440, 100),
    (3840, 2160, 60),
    (3840, 2160, 120),
    (7680, 4320, 30),
];

pub fn run() {
    let server = TestServer::start();
    let mut failures = Vec::new();
    for (width, height, fps) in CASES {
        let name = format!("{width}×{height}@{fps}");
        if std::env::var("QA_ONLY").is_ok_and(|only| only != name) {
            continue;
        }
        if let Err(err) = case(&server, &name, (width, height, fps)) {
            failures.push(format!("{name}: {err}"));
        }
    }
    assert_none(&failures, "failing cases");
}

fn case(
    server: &TestServer,
    name: &str,
    (width, height, fps): (u32, u32, u32),
) -> Result<(), String> {
    let frames = u64::from(fps * 5).min(300);
    let seen = Seen::default();
    let started = try_host(server.config(), width, height, fps)
        .and_then(|host| room_code(&host).map(|code| (host, code)));
    let (mut host, code) = started.inspect_err(|err| println!("{name}: FAILED {err}"))?;
    let mut guest = guest(
        server.config(),
        &code,
        Some(frames),
        DecoderSet::probe(),
        &seen,
    );
    let limit = Duration::from_secs(u64::from(frames as u32 / fps.max(1)) + 30);
    let finished = guest.wait(limit);
    let summary = guest.summary();
    let reason = guest.end_reason();
    let host_reason = host.end_reason();
    let presented = summary.frames_presented;
    let status = if !finished {
        Err(format!(
            "did not finish in {limit:?} ({presented} of {frames})"
        ))
    } else if reason.is_some() || host_reason.is_some() {
        Err(format!("guest {reason:?}, host {host_reason:?}"))
    } else if presented * 10 < frames * 9 {
        Err(format!("{presented} of {frames} presented"))
    } else {
        Ok(())
    };
    let label = status
        .as_ref()
        .map_or_else(|err| format!("FAILED: {err}"), |()| "ok".to_owned());
    println!(
        "{name}: {label} · size seen {:?} · {}",
        seen.size(),
        line(&summary)
    );
    guest.close();
    host.close();
    status
}
