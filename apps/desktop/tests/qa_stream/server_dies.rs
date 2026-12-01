use std::time::{Duration, Instant};

use coroom_session::Session;
use coroom_session::codec::{DecoderSet, EncoderSet};

use crate::common::TestServer;
use crate::sessions::{guest, host, room_code};
use crate::watch::{Seen, advance};

pub fn run() {
    let doomed = TestServer::start();
    let mut host = host(doomed.config(), 1280, 720, 60, EncoderSet::probe());
    let code = room_code(&host).expect("room");
    let seen = Seen::default();
    let mut viewer = guest(doomed.config(), &code, None, DecoderSet::probe(), &seen);
    advance(&host, &viewer, &seen, 60, None, Duration::from_secs(20)).expect("video");
    let events = viewer.events();
    drop(doomed);
    let dropped = Instant::now();
    println!("QA server stopped");
    let mut last = (host.state(), viewer.state());
    while dropped.elapsed() < Duration::from_secs(120) {
        while let Ok(event) = events.try_recv() {
            println!("QA {:?} guest event: {event}", dropped.elapsed());
        }
        let now = (host.state(), viewer.state());
        if now != last {
            println!(
                "QA {:?}: host {:?} · guest {:?} · frames {}",
                dropped.elapsed(),
                now.0,
                now.1,
                seen.frames()
            );
            last = now;
        }
        if viewer.is_finished() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    println!(
        "QA final at {:?}: host {:?} {:?} · guest {:?} {:?} · frames {}",
        dropped.elapsed(),
        host.state(),
        host.end_reason(),
        viewer.state(),
        viewer.end_reason(),
        seen.frames()
    );
    viewer.close();
    host.close();
}
