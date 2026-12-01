use coroom_session::input::gamepad::{PadLink, PadNote};
use coroom_session::input::{Recorded, RecordingSink};
use coroom_session::remote::PadTransport;
use coroom_session::transport::proto::input::{GamepadDevice, GamepadTransport, PadData};
use coroom_session::{Permissions, Session};

use crate::common::TestServer;
use crate::support::*;

pub const PAD_DESCRIPTOR: &[u8] = &[
    0x05, 0x01, 0x09, 0x05, 0xa1, 0x01, 0x85, 0x01, 0x05, 0x09, 0x19, 0x01, 0x29, 0x08, 0x15, 0x00,
    0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x15, 0x00,
    0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x02, 0x81, 0x02, 0xc0,
];

fn pad_with_keyboard() -> Vec<u8> {
    let mut descriptor = PAD_DESCRIPTOR.to_vec();
    descriptor.extend_from_slice(&[
        0x05, 0x01, 0x09, 0x06, 0xa1, 0x01, 0x85, 0x02, 0x05, 0x07, 0x19, 0xe0, 0x29, 0xe7, 0x15,
        0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0xc0,
    ]);
    descriptor
}

pub fn hid_pad(slot: u8, descriptor: Vec<u8>) -> PadData {
    PadData::Device {
        slot,
        device: GamepadDevice {
            name: "Test gamepad".to_owned(),
            vendor: 0x1234,
            product: 0x5678,
            version: 0x0100,
            bus: 3,
            transport: GamepadTransport::Hid {
                descriptor,
                features: Vec::new(),
            },
        },
    }
}

#[test]
fn h_a_raw_gamepad_follows_the_host_choice() {
    let _serial = serial();
    let server = TestServer::start();
    let sink = RecordingSink::new();
    let mut host = host(&server, &sink);
    let code = room_code(&host);
    let mut guest = guest(&server, &code);
    let id = connected(&host, &guest, 0);
    let pad = Permissions {
        gamepad_slot: Some(2),
        ..Permissions::VIEW_ONLY
    };
    allow(&mut host, &guest, id, pad);
    wait_until("slot 2", LIMIT, || sink.assigned_slots() == vec![2]);

    let input = guest.input();
    input.send_pad(hid_pad(2, PAD_DESCRIPTOR.to_vec()));
    wait_until("the raw gamepad", LIMIT, || {
        sink.raw_slots() == vec![2] && input.raw(2)
    });
    let shown = status(&host, id).gamepad.expect("the guest gamepad");
    assert_eq!((shown.vendor, shown.product), (0x1234, 0x5678));
    assert_eq!(shown.transport, PadTransport::Hid);
    assert!(shown.raw && shown.note.is_none(), "{shown:?}");
    input.send_pad(PadData::Report {
        slot: 2,
        data: vec![1, 0x05, 0x80, 0x7f],
    });
    wait_until("the report", LIMIT, || {
        sink.log()
            .contains(&Recorded::RawReport { slot: 2, len: 4 })
    });

    allow(
        &mut host,
        &guest,
        id,
        Permissions {
            gamepad_raw: false,
            ..pad
        },
    );
    wait_until("the converted one", LIMIT, || {
        sink.raw_slots().is_empty() && !input.raw(2)
    });
    assert!(sink.log().contains(&Recorded::RawDisconnected { slot: 2 }));

    input.send_pad(hid_pad(2, pad_with_keyboard()));
    allow(&mut host, &guest, id, pad);
    wait_until("the reason", LIMIT, || {
        status(&host, id)
            .gamepad
            .and_then(|shown| shown.note)
            .is_some_and(|note| note == PadNote::NeedsKeyboardMouse)
            && sink.raw_slots().is_empty()
            && !input.raw(2)
    });
    assert!(!status(&host, id).gamepad.expect("the guest gamepad").raw);
    guest.close();
    host.close();
    drop(server);
}
