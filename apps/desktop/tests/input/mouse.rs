use std::time::{Duration, Instant};

use coroom_desktop::remote::play_script;
use coroom_session::Session;
use coroom_session::input::script::Step;
use coroom_session::input::{InputEvent, RecordingSink};
use coroom_testkit::timing_assert;

use crate::common::TestServer;
use crate::support::*;

fn moves_of(events: &[InputEvent]) -> Vec<(i32, i32)> {
    events
        .iter()
        .filter_map(|event| match event {
            InputEvent::MouseMove { dx, dy } => Some((*dx, *dy)),
            _ => None,
        })
        .collect()
}

#[test]
fn b_a_1000_hz_mouse_loses_nothing_and_keys_keep_their_order() {
    const MOVES: u32 = 3_000;
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut guest = guest(&server, &code);
    let id = connected(&host, &guest, 0);
    allow(&mut host, &guest, id, kbm());

    let keys: Vec<InputEvent> = (0..40u16)
        .flat_map(|i| [key(16 + i % 20, true), key(16 + i % 20, false)])
        .collect();
    let typing = {
        let input = guest.input();
        let keys = keys[20..60].to_vec();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            for event in keys {
                input.send(event);
                std::thread::sleep(Duration::from_millis(50));
            }
        })
    };
    let started = Instant::now();
    let report = play_script(
        &guest.input(),
        &script(
            keys[..20]
                .iter()
                .map(|event| Step::Event(*event))
                .chain([Step::MouseMoves {
                    count: MOVES,
                    hz: 1000.0,
                    dx: 0,
                    dy: -1,
                    numbered: true,
                }])
                .collect(),
        ),
    )
    .expect("script");
    typing.join().expect("typing thread");
    for event in &keys[60..] {
        guest.input().send(*event);
    }
    println!(
        "(b) script: {} events in {:.2} s (at 1000 Hz it would be {:.2} s)",
        report.events,
        report.elapsed.as_secs_f64(),
        f64::from(MOVES) / 1000.0
    );
    assert!(
        started.elapsed() >= Duration::from_millis(2_900),
        "at 1000 Hz"
    );

    let total = u64::from(MOVES) + keys.len() as u64;
    let sum_dx = i64::from(MOVES) * (i64::from(MOVES) + 1) / 2;
    wait_until("every event in the sink", LIMIT, || {
        let events = sink.events_of(id);
        let moves = moves_of(&events);
        moves.iter().map(|&(dx, _)| i64::from(dx)).sum::<i64>() == sum_dx
            && moves.iter().map(|&(_, dy)| i64::from(dy)).sum::<i64>() == -i64::from(MOVES)
            && keys_of(&events).len() == keys.len()
    });
    let events = sink.events_of(id);
    let moves = moves_of(&events);
    let expected: Vec<(i32, i32)> = (1..=MOVES as i32).map(|dx| (dx, -1)).collect();
    let ns = assert_numbered_in_order(moves.iter().map(|&(dx, _)| dx));
    let mut sum_dy = 0i64;
    for (index, (&(_, dy), n)) in moves.iter().zip(&ns).enumerate() {
        sum_dy += i64::from(dy);
        assert_eq!(
            -sum_dy, *n,
            "move {index}: the sum of dy does not count the moves"
        );
    }
    timing_assert!(
        moves.len() == expected.len(),
        "{} moves of {MOVES}: the sender merged those of a stall",
        moves.len()
    );
    timing_assert!(
        moves == expected,
        "the moves arrive one by one and in order"
    );
    assert_eq!(keys_of(&events), keys, "the keys arrive in order");

    let sent = guest.input().sender_stats().expect("sender");
    let arrived = events.len() as u64;
    wait_until("the published counters", LIMIT, || {
        let input = status(&host, id).input;
        input.applied + input.dropped >= arrived
    });
    let input = status(&host, id).input;
    print_latency("(b)", &input);
    let rate = sent.datagrams as f64 / report.elapsed.as_secs_f64();
    println!(
        "(b) sender: {} events, {} datagrams ({rate:.0}/s), {} messages, {} bytes, {} merged",
        sent.events, sent.datagrams, sent.messages, sent.bytes, sent.merged
    );
    timing_assert!(sent.merged == 0, "the sender merged {} moves", sent.merged);
    timing_assert!(
        rate <= 1_040.0,
        "at most one datagram per ms: {rate:.0} per second"
    );
    assert_eq!(sent.messages, 0, "nothing goes over the stream");
    assert_eq!(input.dropped, 0, "{input:?}");
    timing_assert!(
        input.applied == total,
        "{} applied of {total}",
        input.applied
    );
    guest.close();
    host.close();
    drop(server);
}
