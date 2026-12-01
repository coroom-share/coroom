use std::time::Duration;

use coroom_desktop::remote::play_script;
use coroom_session::Session;
use coroom_session::input::script::Step;
use coroom_session::input::{InputEvent, RecordingSink};
use coroom_testkit::timing_assert;

use crate::common::TestServer;
use crate::support::*;

#[test]
fn f_input_latency_on_localhost_is_under_5_ms_at_p95() {
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut guest = guest(&server, &code);
    let id = connected(&host, &guest, 0);
    allow(&mut host, &guest, id, kbm());
    wait_until("the clock offset", LIMIT, || {
        guest.link().is_some_and(|link| link.rtt_ms > 0.0)
    });
    std::thread::sleep(Duration::from_millis(1500));
    const MOVES: u64 = 1_000;
    let keys: Vec<InputEvent> = (0..25)
        .flat_map(|i| [key(30 + i % 10, true), key(30 + i % 10, false)])
        .collect();
    let total = MOVES + keys.len() as u64;
    play_script(
        &guest.input(),
        &script(vec![
            Step::MouseMoves {
                count: MOVES as u32,
                hz: 1000.0,
                dx: 1,
                dy: 1,
                numbered: false,
            },
            Step::Events {
                list: keys,
                hz: 100.0,
            },
        ]),
    )
    .expect("script");
    wait_until("everything applied", LIMIT, || {
        let merged = guest.input().sender_stats().map_or(0, |sent| sent.merged);
        status(&host, id).input.applied + merged >= total
    });
    let input = status(&host, id).input;
    print_latency("(f) host", &input);
    let summary = host.summary();
    let in_summary = summary.input.expect("input latency in the summary");
    print_latency("(f) host summary", &in_summary);
    assert!(input.samples > 0, "{input:?}");
    timing_assert!(
        input.samples >= 300,
        "only {} latency samples",
        input.samples
    );
    timing_assert!(
        input.p95_us < 5_000,
        "input p95 {:.3} ms",
        input.p95_us as f64 / 1000.0
    );
    wait_until("the report on the guest", LIMIT, || {
        guest
            .summary()
            .input
            .is_some_and(|report| report.applied >= input.applied)
    });
    let shown = guest.summary().input.expect("report");
    println!(
        "(f) guest overlay: input: {:.1} ms (p95 {:.1})",
        shown.p50_us as f64 / 1000.0,
        shown.p95_us as f64 / 1000.0
    );
    guest.close();
    host.close();
    drop(server);
}

fn dxs_of(events: &[InputEvent]) -> Vec<i32> {
    events
        .iter()
        .filter_map(|event| match event {
            InputEvent::MouseMove { dx, .. } => Some(*dx),
            _ => None,
        })
        .collect()
}

#[test]
fn g_input_through_the_relay_arrives_complete() {
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut account = server.config();
    account.force_relay = true;
    let mut guest = start_guest(account, &code);
    let id = connected(&host, &guest, 0);
    assert_eq!(
        status(&host, id).path,
        Some(coroom_transport::Path::Relayed)
    );
    allow(&mut host, &guest, id, kbm());
    play_script(
        &guest.input(),
        &script(vec![
            Step::Event(key(44, true)),
            Step::MouseMoves {
                count: 1000,
                hz: 1000.0,
                dx: 0,
                dy: 0,
                numbered: true,
            },
            Step::Event(key(44, false)),
        ]),
    )
    .expect("script");
    wait_until("everything through the relay", LIMIT, || {
        let events = sink.events_of(id);
        keys_of(&events).len() >= 2
            && dxs_of(&events).iter().map(|&dx| i64::from(dx)).sum::<i64>() == 500_500
    });
    let events = sink.events_of(id);
    assert_eq!(keys_of(&events), vec![key(44, true), key(44, false)]);
    assert_numbered_in_order(dxs_of(&events));
    timing_assert!(
        dxs_of(&events) == (1..=1000).collect::<Vec<_>>(),
        "the 1000 moves did not arrive one by one ({}): the sender merged those of a stall",
        dxs_of(&events).len()
    );
    print_latency("(g) relay", &status(&host, id).input);
    guest.close();
    host.close();
    drop(server);
}
