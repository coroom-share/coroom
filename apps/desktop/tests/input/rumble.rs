use coroom_session::input::gamepad::PadLink;
use coroom_session::input::{RecordingSink, Rumble};
use coroom_session::{Permissions, Session};

use crate::common::TestServer;
use crate::support::*;

#[test]
fn i_rumble_reaches_only_the_guest_of_its_slot() {
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut first = guest(&server, &code);
    let first_id = connected(&host, &first, 0);
    let mut second = guest(&server, &code);
    let second_id = connected(&host, &second, 1);
    let slot = |slot| Permissions {
        gamepad_slot: Some(slot),
        ..Permissions::VIEW_ONLY
    };
    allow(&mut host, &first, first_id, slot(2));
    allow(&mut host, &second, second_id, slot(3));
    wait_until("slots 2 and 3", LIMIT, || {
        sink.assigned_slots() == vec![2, 3]
    });
    let (one, two) = (first.input(), second.input());

    sink.push_rumble(3, Rumble::new(0x1000, 0x2000));
    sink.push_rumble(2, Rumble::new(0xFFFF, 0));
    sink.push_rumble(4, Rumble::new(0x0101, 0x0101));
    wait_until("the rumble of both", LIMIT, || {
        one.rumble(2) == Rumble::new(0xFFFF, 0) && two.rumble(3) == Rumble::new(0x1000, 0x2000)
    });
    assert_eq!(one.rumble(3), Rumble::OFF);
    assert_eq!(two.rumble(2), Rumble::OFF);
    assert_eq!(one.rumble(4), Rumble::OFF);

    sink.push_rumble(2, Rumble::new(0x4000, 0x4000));
    sink.push_rumble(2, Rumble::OFF);
    wait_until("the stop of the first", LIMIT, || {
        one.rumble(2) == Rumble::OFF
    });
    assert_eq!(
        two.rumble(3),
        Rumble::new(0x1000, 0x2000),
        "the other keeps going"
    );

    allow(&mut host, &second, second_id, Permissions::VIEW_ONLY);
    assert_eq!(two.rumble(3), Rumble::OFF);
    allow(&mut host, &second, second_id, slot(3));
    assert_eq!(two.rumble(3), Rumble::OFF);

    first.close();
    second.close();
    host.close();
    drop(server);
}
