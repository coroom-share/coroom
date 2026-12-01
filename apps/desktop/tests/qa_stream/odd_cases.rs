use std::time::Duration;

use coroom_session::codec::{DecoderBackend, DecoderSet, EncoderSet};
use coroom_session::remote::RemoteSession;
use coroom_session::{GuestId, Session, SessionState};
use coroom_transport::lossy::LossyConfig;

use crate::common::TestServer;
use crate::sessions::{behind_proxy, guest, host, room_code, without_candidates};
use crate::watch::{Seen, advance, assert_none, line, note};

const STEP: Duration = Duration::from_secs(15);

pub fn run() {
    let server = TestServer::start();
    let mut failures: Vec<String> = Vec::new();
    room_life(&server, &mut failures);
    lossy(&server, &mut failures);
    assert_none(&failures, "failing cases");
}

fn room_life(server: &TestServer, failures: &mut Vec<String>) {
    let mut host1 = host(server.config(), 1920, 1080, 60, EncoderSet::probe());
    let code = room_code(&host1).expect("room");
    for round in 1..=5 {
        let seen = Seen::default();
        let mut visitor = guest(server.config(), &code, None, DecoderSet::probe(), &seen);
        note(
            failures,
            &format!("join and leave, round {round}"),
            advance(&host1, &visitor, &seen, 30, None, STEP).map(|_| ()),
        );
        visitor.close();
    }
    let (seen_a, seen_b) = (Seen::default(), Seen::default());
    let mut a = guest(server.config(), &code, None, DecoderSet::probe(), &seen_a);
    let software = DecoderSet::probe().only_backend(Some(DecoderBackend::Software));
    let mut b = guest(server.config(), &code, None, software, &seen_b);
    note(
        failures,
        "two guests: the probed one",
        advance(&host1, &a, &seen_a, 120, None, STEP).map(|_| ()),
    );
    note(
        failures,
        "two guests: the software one",
        advance(&host1, &b, &seen_b, 120, None, STEP).map(|_| ()),
    );
    println!("  A: {}\n  B: {}", line(&a.summary()), line(&b.summary()));
    kick_newest(&mut host1, &mut b, failures);
    note(
        failures,
        "A continues after kicking B",
        advance(&host1, &a, &seen_a, 60, None, STEP).map(|_| ()),
    );
    let first = a.reconnect().map_err(|err| err.to_string());
    let second = a.reconnect().map_err(|err| err.to_string());
    note(
        failures,
        "two reconnections in a row",
        first.and(second).and_then(|()| {
            advance(&host1, &a, &seen_a, 120, None, Duration::from_secs(30)).map(|_| ())
        }),
    );
    host1.close();
    let ended = a.wait(Duration::from_secs(15));
    note(
        failures,
        "close the room with the guest inside",
        if ended {
            Ok(())
        } else {
            Err("the guest did not finish in 15 s".to_owned())
        },
    );
    println!(
        "  A finished with: {:?} (state {:?})",
        a.end_reason(),
        a.state()
    );
    a.close();
    b.close();
}

fn kick_newest(host: &mut RemoteSession, b: &mut RemoteSession, failures: &mut Vec<String>) {
    let Some(id) = host
        .guests()
        .iter()
        .map(|status| status.guest)
        .max_by_key(|id: &GuestId| id.0)
    else {
        return;
    };
    let kicked = host.kick(id).map_err(|err| err.to_string());
    let finished = b.wait(Duration::from_secs(10));
    note(
        failures,
        "kick B",
        kicked.and_then(|()| {
            if finished {
                Ok(())
            } else {
                Err("B is still in the room 10 s later".to_owned())
            }
        }),
    );
    println!("  B finished with: {:?}", b.end_reason());
}

fn lossy(server: &TestServer, failures: &mut Vec<String>) {
    let (proxy, host_config) = behind_proxy(
        server,
        LossyConfig {
            loss: 0.10,
            delay: Duration::from_millis(20),
            jitter: Duration::from_millis(10),
            rate_bps: None,
            queue_limit: Duration::from_millis(200),
            seed: 7,
            outages: None,
        },
    );
    let mut lossy_host = host(host_config, 1920, 1080, 60, EncoderSet::probe());
    let code = room_code(&lossy_host).expect("room with loss");
    let seen = Seen::default();
    let mut lossy_guest = guest(
        without_candidates(server),
        &code,
        Some(600),
        DecoderSet::probe(),
        &seen,
    );
    let finished = lossy_guest.wait(Duration::from_secs(60));
    let summary = lossy_guest.summary();
    println!("  with 10 % loss: {}", line(&summary));
    note(
        failures,
        "10 % loss, 600 frames",
        if !finished {
            Err(format!(
                "did not finish: {} presented",
                summary.frames_presented
            ))
        } else if let Some(reason) = lossy_guest.end_reason() {
            Err(format!("finished with {reason:?}"))
        } else {
            Ok(())
        },
    );
    lossy_guest.close();
    lossy_host.close();
    drop(proxy);
    assert_eq!(lossy_host.state(), SessionState::Closed);
}
