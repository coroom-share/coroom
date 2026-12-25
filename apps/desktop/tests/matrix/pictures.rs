use std::time::{Duration, Instant};

use coroom_session::SessionError;
use coroom_session::codec::picture::{Picture, prepare_rgba};
use coroom_session::remote::{ChatError, ChatImageId, ChatImageState, RemoteSession};
use coroom_testkit::timing_assert;
use coroom_transport::lossy::LossyConfig;

use crate::measure::Row;
use crate::{FPS, common};

const LIMIT: Duration = Duration::from_secs(15);

const MOST_ROUNDS: u32 = 6;

const TIGHT_KBPS: u64 = 1_200;

pub fn tight() -> LossyConfig {
    LossyConfig {
        loss: 0.0,
        delay: Duration::from_millis(10),
        jitter: Duration::ZERO,
        rate_bps: Some(TIGHT_KBPS * 1000),
        ..LossyConfig::contract()
    }
}

fn noise(seed: u32) -> Picture {
    let mut value = seed;
    let rgba: Vec<u8> = (0..256u32 * 256 * 4)
        .map(|index| {
            if index % 4 == 3 {
                return u8::MAX;
            }
            value = value.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (value >> 24) as u8
        })
        .collect();
    prepare_rgba(256, 256, &rgba).expect("picture")
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + LIMIT;
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn send(session: &RemoteSession, picture: &Picture) -> ChatImageId {
    let mut sent = None;
    until("a picture to be accepted", || {
        match session.send_chat_image(picture, "") {
            Ok(id) => sent = Some(id),
            Err(SessionError::Chat(ChatError::Opening | ChatError::NoHost | ChatError::NoKeys)) => {
            }
            Err(err) => panic!("the picture was refused: {err}"),
        }
        sent.is_some()
    });
    sent.expect("identifier")
}

fn arrived(session: &RemoteSession, id: ChatImageId, picture: &Picture, what: &str) {
    until(what, || {
        session.chat_image_state(id) == Some(ChatImageState::Ready)
    });
    assert_eq!(
        session.chat_image(id).as_deref(),
        Some(&picture.bytes),
        "{what}"
    );
}

pub fn exchange(host: &RemoteSession, guest: &RemoteSession, busy_frames: u64) {
    let presented = || guest.summary().frames_presented;
    until("a second of video", || presented() >= u64::from(FPS));
    let mut rounds = 0;
    while rounds < MOST_ROUNDS && presented() < busy_frames {
        let up = noise(2 * rounds + 1);
        let down = noise(2 * rounds + 2);
        assert!(up.bytes.len() > 50_000, "{} bytes", up.bytes.len());
        let from_guest = send(guest, &up);
        let from_host = send(host, &down);
        arrived(host, from_guest, &up, "the guest's picture at the host");
        arrived(guest, from_host, &down, "the host's picture at the guest");
        rounds += 1;
    }
    println!(
        "{rounds} pictures each way while {} frames went by",
        presented()
    );
    assert!(rounds > 0, "no picture crossed while video played");
}

pub fn compare(quiet: &Row, busy: &Row) {
    for row in [quiet, busy] {
        println!(
            "{:.0} kbit/s encoded, latency p50 {:.1} ms, p95 {:.1} ms",
            row.encoded_kbps, row.latency_p50_ms, row.latency_p95_ms
        );
    }
    let factor = common::load_factor();
    timing_assert!(
        busy.fps >= quiet.fps - 1.0,
        "pictures cost frames: {:.1} fps against {:.1}",
        busy.fps,
        quiet.fps
    );
    timing_assert!(
        busy.latency_p50_ms <= quiet.latency_p50_ms + 10.0 * factor,
        "pictures added latency: p50 {:.1} ms against {:.1} ms",
        busy.latency_p50_ms,
        quiet.latency_p50_ms
    );
    timing_assert!(
        f64::from(busy.target_kbps) >= 0.7 * f64::from(quiet.target_kbps),
        "pictures pushed the video target from {} to {} kbit/s",
        quiet.target_kbps,
        busy.target_kbps
    );
}
