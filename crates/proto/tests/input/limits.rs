use coroom_proto::hid::{MAX_DESCRIPTOR, MAX_REPORT_BYTES};
use coroom_proto::input::*;

fn packet(events: Vec<InputEvent>, pads: Vec<PadData>) -> InputPacket {
    InputPacket {
        seq: 1,
        sent_us: 0,
        queued_us: 0,
        events,
        edge_seq: 0,
        state: InputState::default(),
        pads,
    }
}

#[test]
fn too_many_events_are_rejected() {
    let packet = packet(vec![InputEvent::ReleaseAll; MAX_EVENTS + 1], Vec::new());
    assert_eq!(
        packet.to_bytes(),
        Err(InputWireError::TooManyEvents(MAX_EVENTS + 1))
    );
    let raw = postcard::to_stdvec(&packet).expect("serialize");
    assert!(matches!(
        InputPacket::from_bytes(&raw),
        Err(InputWireError::TooManyEvents(_))
    ));
}

#[test]
fn the_borrowed_view_serializes_like_the_packet() {
    let state = InputState {
        keys: (0..MAX_PRESSED_KEYS as u16).map(|k| 300 + k * 7).collect(),
        buttons: 0x1f,
        motion: (i32::MIN, i32::MAX),
        wheel: (-120_000, 120_000),
        absolute: Some((u16::MAX, u16::MAX)),
        gamepad: Some(GamepadState {
            slot: 8,
            kind: GamepadKind::Xbox,
            buttons: u16::MAX,
            axes: [i16::MIN, i16::MAX, i16::MIN, i16::MAX, i16::MAX, i16::MIN],
        }),
    };
    let packet = InputPacket {
        seq: u32::MAX,
        sent_us: u32::MAX,
        queued_us: u16::MAX,
        events: vec![
            InputEvent::MouseMove {
                dx: i32::MIN,
                dy: i32::MAX
            };
            MAX_EVENTS
        ],
        edge_seq: u16::MAX,
        state,
        pads: vec![
            PadData::Report {
                slot: 1,
                data: vec![0xff; 50],
            };
            MAX_PADS
        ],
    };
    let view = InputPacketRef {
        seq: packet.seq,
        sent_us: packet.sent_us,
        queued_us: packet.queued_us,
        events: &packet.events,
        edge_seq: packet.edge_seq,
        state: &packet.state,
        pads: &packet.pads,
    };
    let mut buf = [0u8; MAX_PACKET_BYTES];
    let written = view.write_to(&mut buf).expect("fits");
    assert_eq!(written, packet.to_bytes().unwrap().as_slice());
    assert_eq!(InputPacket::from_bytes(written).unwrap(), packet);
    assert!(written.len() < MAX_PACKET_BYTES, "{} bytes", written.len());

    let extra = vec![InputEvent::ReleaseAll; MAX_EVENTS + 1];
    let too_many = InputPacketRef {
        events: &extra,
        ..view
    };
    assert_eq!(
        too_many.write_to(&mut buf).err(),
        Some(InputWireError::TooManyEvents(MAX_EVENTS + 1))
    );
    let mut small = [0u8; 8];
    assert!(matches!(
        view.write_to(&mut small),
        Err(InputWireError::Postcard(_))
    ));
}

#[test]
fn pad_data_out_of_bounds_is_rejected() {
    let report = |len: usize| PadData::Report {
        slot: 1,
        data: vec![0; len],
    };
    assert!(report(64).check().is_ok());
    assert!(report(0).check().is_err());
    assert!(report(MAX_REPORT_BYTES + 1).check().is_err());
    let device = |transport| PadData::Device {
        slot: 1,
        device: GamepadDevice {
            name: "Example Pad".into(),
            vendor: 0x1234,
            product: 0x5678,
            version: 0x0111,
            bus: 3,
            transport,
        },
    };
    let hid = |descriptor, features| {
        device(GamepadTransport::Hid {
            descriptor,
            features,
        })
        .check()
    };
    assert!(hid(vec![0; 200], vec![(5, vec![0; 41])]).is_ok());
    assert!(hid(vec![0; MAX_DESCRIPTOR + 1], Vec::new()).is_err());
    assert!(hid(vec![0; 10], vec![(1, vec![0; 400]); MAX_FEATURES + 1]).is_err());
    let big = InputMessage {
        seq: 1,
        pads: vec![device(GamepadTransport::Hid {
            descriptor: vec![0xAB; MAX_DESCRIPTOR],
            features: vec![(1, vec![0xCD; 256]); MAX_FEATURE_BYTES / 256],
        })],
    };
    let bytes = big.to_bytes().expect("fits");
    assert!(bytes.len() + 64 <= MAX_STREAM_FRAME, "{}", bytes.len());
    let too_many = packet(Vec::new(), vec![report(8); MAX_PADS + 1]);
    assert!(matches!(too_many.to_bytes(), Err(InputWireError::Pad(_))));
}
