use coroom_session::transport::crypto::hpke::{PAIRWISE_SECRET_LENGTH, PairwiseSecret};
use coroom_session::transport::crypto::input::{Channel, InputCipher, Role};
use coroom_session::transport::proto::input::{
    GamepadDevice, GamepadTransport, InputEvent, InputMessage, InputPacket, InputState,
    MouseButton, PadData, datagram_header, stream_frame,
};

use crate::common::{PAD_DESCRIPTOR, Seeds, chunks, prefixed};

fn events() -> Vec<InputEvent> {
    vec![
        InputEvent::Key {
            code: 30,
            pressed: true,
        },
        InputEvent::MouseButton {
            button: MouseButton::Left,
            pressed: false,
        },
        InputEvent::MouseMove { dx: -5, dy: 12 },
        InputEvent::MouseMoveAbsolute { x: 100, y: 200 },
        InputEvent::Wheel { dx: 0, dy: -1 },
        InputEvent::ReleaseAll,
        InputEvent::Text { ch: 'ñ' },
    ]
}

fn packet() -> InputPacket {
    let events = events();
    let mut state = InputState::default();
    for event in &events {
        state.apply(event);
    }
    InputPacket {
        seq: 4,
        sent_us: 1_000,
        queued_us: 250,
        events,
        edge_seq: 7,
        state,
        pads: vec![PadData::Report {
            slot: 1,
            data: vec![0x01, 0x80, 0x80, 0x80, 0x80, 0x08, 0x00, 0x00],
        }],
    }
}

fn message() -> InputMessage {
    InputMessage {
        seq: 2,
        pads: vec![PadData::Device {
            slot: 1,
            device: GamepadDevice {
                name: "Test gamepad".to_owned(),
                vendor: 0x1234,
                product: 0x5678,
                version: 0x0100,
                bus: 3,
                transport: GamepadTransport::Hid {
                    descriptor: PAD_DESCRIPTOR.to_vec(),
                    features: vec![(2, vec![2, 0, 0, 0])],
                },
            },
        }],
    }
}

pub fn input(seeds: &mut Seeds) {
    let packet_bytes = packet().to_bytes().expect("packet");
    let message_bytes = message().to_bytes().expect("message");
    seeds.write("proto_input", "packet", &prefixed(&[0], &packet_bytes));
    seeds.write("proto_input", "message", &prefixed(&[1], &message_bytes));
    seeds.write(
        "proto_input",
        "datagram",
        &prefixed(&[2], &prefixed(&datagram_header(0xdead_beef), &[1; 30])),
    );
    let stream = stream_frame(&message_bytes).expect("frame");
    seeds.write(
        "proto_input",
        "stream",
        &prefixed(&[3], &chunks([&stream[..3], &stream[3..]])),
    );
    seeds.write("proto_hid", "gamepad", PAD_DESCRIPTOR);
    let secret = PairwiseSecret::new([0x42; PAIRWISE_SECRET_LENGTH]);
    let mut guest = InputCipher::from_pairwise(&secret, Role::Guest).expect("input keys");
    let mut sealed = Vec::new();
    let mut opens = Vec::new();
    for seq in [0u64, 1, 5, 3] {
        sealed.clear();
        guest
            .seal(
                Channel::Datagram,
                seq.max(guest.next_seq(Channel::Datagram)),
                &packet_bytes,
                &mut sealed,
            )
            .expect("seal");
        opens.push(sealed.clone());
    }
    opens.push(opens[0].clone());
    seeds.write(
        "crypto_input",
        "valid-sealed",
        &prefixed(&[0], &chunks(opens.iter().map(Vec::as_slice))),
    );
    let mut sealing = vec![1];
    for (skip, part) in [(0u8, &packet_bytes), (3, &message_bytes)] {
        sealing.push(skip % 2);
        sealing.push(skip);
        sealing.extend_from_slice(&chunks([part.as_slice()]));
    }
    seeds.write("crypto_input", "seal-and-open", &sealing);
}
