use coroom_desktop::remote::play_script;
use coroom_session::Session;
use coroom_session::input::script::Step;
use coroom_session::input::{GamepadButton, InputEvent, RecordingSink};
use coroom_testkit::timing_assert;

use crate::common::TestServer;
use crate::support::*;

#[test]
fn a_without_permission_nothing_arrives_and_it_is_counted() {
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut guest = guest(&server, &code);
    let id = connected(&host, &guest, 0);
    assert_eq!(guest.input().allowed().label(), "view only");

    let report = play_script(
        &guest.input(),
        &script(vec![
            Step::MouseMoves {
                count: 200,
                hz: 1000.0,
                dx: 1,
                dy: 1,
                numbered: false,
            },
            Step::Event(key(30, true)),
            Step::Event(key(30, false)),
            Step::Event(InputEvent::GamepadButton {
                slot: 1,
                button: GamepadButton::A,
                pressed: true,
            }),
        ]),
    )
    .expect("script");
    assert_eq!(report.events, 203);
    let merged = || guest.input().sender_stats().map_or(0, |sent| sent.merged);
    wait_until("the counted drops", LIMIT, || {
        status(&host, id).input.dropped + merged() >= 203
    });
    let input = status(&host, id).input;
    let merged = merged();
    print_latency("(a)", &input);
    assert_eq!(input.applied, 0, "{input:?}");
    assert_eq!(
        input.dropped + merged,
        203,
        "{} dropped and {merged} merged in the sender: {input:?}",
        input.dropped
    );
    timing_assert!(
        input.dropped == 203,
        "{} dropped of 203 ({merged} merged in the sender)",
        input.dropped
    );
    assert!(
        sink.events_of(id).is_empty(),
        "nothing reaches the sink: {:?}",
        sink.log()
    );
    wait_until("the input report on the guest", LIMIT, || {
        guest
            .input()
            .report()
            .is_some_and(|r| r.dropped >= input.dropped)
    });
    guest.close();
    host.close();
    drop(server);
}
