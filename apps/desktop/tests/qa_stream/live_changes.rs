use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{Codec, DecoderSet, EncoderSet};
use coroom_session::remote::{RemoteSession, VideoChange};
use coroom_session::transport::proto::video::fit;

use crate::common::TestServer;
use crate::sessions::{guest, host, room_code};
use crate::watch::{Seen, advance, assert_none, check, line};

const SOURCES: [(u32, u32, u32); 9] = [
    (1280, 720, 30),
    (3840, 2160, 60),
    (2560, 1440, 144),
    (640, 360, 15),
    (1366, 768, 75),
    (1199, 808, 60),
    (1285, 807, 60),
    (1920, 1080, 240),
    (1920, 1080, 60),
];

fn codec_change(codec: Option<Codec>, max_kbps: Option<u32>) -> VideoChange {
    VideoChange {
        encoders: Some(EncoderSet::probe().only_codec(codec)),
        max_kbps,
        ..Default::default()
    }
}

fn burst(host: &mut RemoteSession, failures: &mut Vec<String>) {
    let started = Instant::now();
    for i in 0..20u32 {
        let result = if i % 2 == 0 {
            let (width, height, fps) = if i % 4 == 0 {
                (1280, 720, 120)
            } else {
                (1920, 1080, 60)
            };
            host.switch_capture(Box::new(SyntheticCapturer::new(width, height, fps)), None)
        } else {
            let codec = [Some(Codec::H264), Some(Codec::Av1), Some(Codec::Hevc), None]
                [(i as usize / 2) % 4];
            host.set_video(codec_change(codec, Some(5_000 + i * 1_000)))
        };
        if let Err(err) = result {
            failures.push(format!("burst {i}: {err}"));
            println!("burst {i}: FAILED {err}");
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    println!("burst sent in {:?}", started.elapsed());
}

pub fn run() {
    let server = TestServer::start();
    let mut host = host(server.config(), 1920, 1080, 60, EncoderSet::probe());
    let code = room_code(&host).expect("room");
    let seen = Seen::default();
    let mut guest = guest(server.config(), &code, None, DecoderSet::probe(), &seen);
    let step = Duration::from_secs(15);
    let mut failures: Vec<String> = Vec::new();
    check(
        &mut failures,
        "start 1920×1080@60",
        advance(&host, &guest, &seen, 60, Some((1920, 1080)), step),
    );
    for (width, height, fps) in SOURCES {
        let (w, h) = fit((width, height), (1920, 1080));
        let switched = host
            .switch_capture(Box::new(SyntheticCapturer::new(width, height, fps)), None)
            .map_err(|err| format!("switch_capture: {err}"))
            .and_then(|()| {
                let expected = Some((w & !1, h & !1));
                advance(&host, &guest, &seen, u64::from(fps), expected, step)
            });
        check(
            &mut failures,
            &format!("source → {width}×{height}@{fps}"),
            switched,
        );
    }
    for (label, codec) in [
        ("H.264", Some(Codec::H264)),
        ("HEVC", Some(Codec::Hevc)),
        ("AV1", Some(Codec::Av1)),
        ("auto", None),
    ] {
        let changed = host
            .set_video(codec_change(codec, None))
            .map_err(|err| format!("set_video: {err}"))
            .and_then(|()| advance(&host, &guest, &seen, 120, None, step));
        check(&mut failures, &format!("codec → {label}"), changed);
        println!(
            "  video now: {:?} / guest {:?}",
            host.summary().video,
            guest.summary().video
        );
    }
    for kbps in [300, 500_000, 1_000, 50_000] {
        let changed = host
            .set_video(VideoChange {
                encoders: None,
                max_kbps: Some(kbps),
                ..Default::default()
            })
            .map_err(|err| format!("set_video: {err}"))
            .and_then(|()| advance(&host, &guest, &seen, 60, None, step));
        check(
            &mut failures,
            &format!("max bitrate → {kbps} kbit/s"),
            changed,
        );
    }
    burst(&mut host, &mut failures);
    check(
        &mut failures,
        "after the burst (1920×1080)",
        advance(&host, &guest, &seen, 120, Some((1920, 1080)), step),
    );
    println!("guest: {}", line(&guest.summary()));
    println!("host: {:?}", host.summary().video);
    guest.close();
    host.close();
    assert_none(&failures, "failing steps");
}
