use std::sync::Arc;
use std::time::Duration;

use coroom_session::Session;
use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::LatencyLedger;
use coroom_session::loopback::LoopbackConfig;
use coroom_session::remote::RemoteSession;
use coroom_session::transport::proto::video::fit;

use crate::common::TestServer;
use crate::sessions::{config, guest, host, room_code, try_host};
use crate::watch::{Seen, SeenSink, advance, assert_none, check, line};

const STEP: Duration = Duration::from_secs(20);

pub fn run() {
    let mut failures: Vec<String> = Vec::new();
    let server = TestServer::start();
    odd_size(&server, &mut failures);
    mixed_decoders(&server, &mut failures);
    yuv444(&server, &mut failures);
    drop(server);
    assert_none(&failures, "failing cases");
}

fn odd_size(server: &TestServer, failures: &mut Vec<String>) {
    let mut odd = match try_host(server.config(), 1001, 701, 50) {
        Ok(odd) => odd,
        Err(err) => {
            println!("open at 1001×701: FAILED {err}");
            failures.push(err);
            return;
        }
    };
    let code = room_code(&odd).expect("odd room");
    let seen = Seen::default();
    let mut viewer = guest(server.config(), &code, None, DecoderSet::probe(), &seen);
    check(
        failures,
        "open at 1001×701 (cap 1000×700: 998×700 comes out, keeping its aspect ratio)",
        advance(
            &odd,
            &viewer,
            &seen,
            50,
            Some(fit((1001, 701), (1000, 700))),
            STEP,
        ),
    );
    viewer.close();
    odd.close();
}

fn mixed_decoders(server: &TestServer, failures: &mut Vec<String>) {
    let mut host2 = host(server.config(), 1920, 1080, 60, EncoderSet::probe());
    let code = room_code(&host2).expect("room");
    let (seen_all, seen_h264) = (Seen::default(), Seen::default());
    let mut all = guest(server.config(), &code, None, DecoderSet::probe(), &seen_all);
    check(
        failures,
        "guest with everything",
        advance(&host2, &all, &seen_all, 60, None, STEP),
    );
    println!("  video with one guest: {:?}", host2.summary().video);
    let mut h264 = guest(
        server.config(),
        &code,
        None,
        DecoderSet::openh264(),
        &seen_h264,
    );
    check(
        failures,
        "one that only decodes H.264 joins",
        advance(&host2, &h264, &seen_h264, 60, None, STEP),
    );
    check(
        failures,
        "the one with everything continues",
        advance(&host2, &all, &seen_all, 60, None, STEP),
    );
    println!(
        "  video with both: host {:?} · everything {:?} · H.264 only {:?}",
        host2.summary().video,
        all.summary().video,
        h264.summary().video
    );
    h264.close();
    std::thread::sleep(Duration::from_secs(3));
    check(
        failures,
        "the H.264 one leaves",
        advance(&host2, &all, &seen_all, 120, None, STEP),
    );
    println!(
        "  video after it left: {:?} / guest {:?}",
        host2.summary().video,
        all.summary().video
    );
    all.close();
    host2.close();
}

fn yuv444(server: &TestServer, failures: &mut Vec<String>) {
    let host_account = server.config();
    let mut host3 = RemoteSession::host(
        host_account.identity,
        host_account.config,
        Box::new(SyntheticCapturer::new(1920, 1080, 60)),
        EncoderSet::probe(),
        LoopbackConfig {
            yuv444: true,
            ..config(1920, 1080, 60, 20_000)
        },
        Arc::new(LatencyLedger::new()),
    );
    host3.start().expect("4:4:4 host");
    let code = room_code(&host3).expect("4:4:4 room");
    let seen = Seen::default();
    let viewer_account = server.config();
    let mut viewer = RemoteSession::guest(
        viewer_account.identity,
        viewer_account.config,
        &code,
        DecoderSet::probe(),
        Box::new(SeenSink(seen.clone())),
        None,
        Arc::new(LatencyLedger::new()),
    );
    viewer.start().expect("4:4:4 guest");
    check(
        failures,
        "4:4:4",
        advance(&host3, &viewer, &seen, 120, None, STEP),
    );
    println!(
        "  4:4:4: host {:?} · guest {}",
        host3.summary().video,
        line(&viewer.summary())
    );
    viewer.close();
    host3.close();
}
