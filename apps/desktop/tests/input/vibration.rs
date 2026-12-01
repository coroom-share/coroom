use coroom_session::input::RecordingSink;
use coroom_session::input::gamepad::PadLink;
use coroom_session::{Permissions, Session};

use crate::common::TestServer;
use crate::raw_pad::{PAD_DESCRIPTOR, hid_pad};
use crate::support::*;

fn collect_outputs(
    input: &impl PadLink,
    seen: &mut Vec<(u8, Vec<u8>)>,
    what: &str,
    until: impl Fn(&[(u8, Vec<u8>)]) -> bool,
) {
    wait_until(what, LIMIT, || {
        seen.extend(input.outputs());
        until(seen)
    });
}

#[test]
fn i_vibration_reaches_only_the_guest_of_its_slot() {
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
    one.send_pad(hid_pad(2, PAD_DESCRIPTOR.to_vec()));
    two.send_pad(hid_pad(3, PAD_DESCRIPTOR.to_vec()));
    wait_until("both raw gamepads", LIMIT, || {
        sink.raw_slots() == vec![2, 3] && one.raw(2) && two.raw(3)
    });

    sink.push_output(3, vec![0x05, 0x10, 0x20]);
    sink.push_output(2, vec![0x05, 0xFF, 0x00]);
    sink.push_output(4, vec![0x05, 0x01, 0x01]);
    sink.push_output(2, vec![0x05, 0x00, 0x00]);
    let (mut got_one, mut got_two) = (Vec::new(), Vec::new());
    collect_outputs(&one, &mut got_one, "the vibration of the first", |seen| {
        seen.len() >= 2
    });
    collect_outputs(&two, &mut got_two, "the vibration of the second", |seen| {
        !seen.is_empty()
    });
    assert_eq!(
        got_one,
        vec![(2, vec![0x05, 0xFF, 0x00]), (2, vec![0x05, 0x00, 0x00])]
    );
    assert_eq!(got_two, vec![(3, vec![0x05, 0x10, 0x20])]);

    allow(
        &mut host,
        &first,
        first_id,
        Permissions {
            gamepad_raw: false,
            ..slot(2)
        },
    );
    wait_until("the first converted", LIMIT, || {
        sink.raw_slots() == vec![3] && !one.raw(2)
    });
    sink.push_output(2, vec![0x05, 0x80, 0x80]);
    sink.push_output(3, vec![0x05, 0x00, 0x00]);
    collect_outputs(&two, &mut got_two, "the stop of the second", |seen| {
        seen.len() >= 2
    });
    assert_eq!(got_two[1], (3, vec![0x05, 0x00, 0x00]));
    got_one.clear();
    got_one.extend(one.outputs());
    assert!(got_one.is_empty(), "{got_one:?}");

    first.close();
    second.close();
    host.close();
    drop(server);
}
