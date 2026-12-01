use coroom_proto::codec::decode;
use coroom_proto::control::{
    ControlMessage, Feedback, PadState, control_datagram, control_datagram_tagged, display_text,
    is_control_datagram, parse_control_datagram, parse_control_datagram_tagged,
};
use coroom_proto::media::{ObjectHeader, Track};

#[test]
fn urgent_messages_round_trip_in_a_control_datagram() {
    let nack = ControlMessage::Nack {
        track: Track::Video,
        group: 77,
        missing: vec![0, 3, 9],
    };
    let datagram = control_datagram(&nack).expect("fits");
    assert!(is_control_datagram(&datagram));
    assert!(!coroom_proto::input::is_input_datagram(&datagram));
    assert!(!coroom_proto::audio::is_audio_datagram(&datagram));
    assert_eq!(parse_control_datagram(&datagram), Ok(nack));
    let request = ControlMessage::KeyframeRequest { group: 5 };
    let datagram = control_datagram(&request).expect("fits");
    assert_eq!(parse_control_datagram(&datagram), Ok(request));
    assert_eq!(control_datagram(&ControlMessage::Bye), None);
    let mut forged = control_datagram(&ControlMessage::KeyframeRequest { group: 0 }).expect("fits")
        [..ObjectHeader::LEN]
        .to_vec();
    let body = postcard::to_allocvec(&ControlMessage::Bye).expect("bye");
    forged[12..14].copy_from_slice(&(body.len() as u16).to_be_bytes());
    forged.extend_from_slice(&body);
    assert!(parse_control_datagram(&forged).is_err());
    let huge = ControlMessage::Nack {
        track: Track::Video,
        group: 1,
        missing: (0..1000).collect(),
    };
    assert_eq!(control_datagram(&huge), None);
    let feedback = ControlMessage::Feedback(Feedback {
        highest_group: u32::MAX,
        received_bytes: u64::MAX,
        lost_objects: u32::MAX,
        owd_samples: (0..64)
            .map(|i| (u32::MAX - i, i32::MIN + i as i32))
            .collect(),
        ecn_ce: u32::MAX,
    });
    assert!(feedback.is_urgent());
    let datagram = control_datagram_tagged(&feedback, 7).expect("fits");
    assert_eq!(
        parse_control_datagram_tagged(&datagram),
        Ok((7, feedback.clone()))
    );
    assert_eq!(parse_control_datagram(&datagram), Ok(feedback));
    let cursor = ControlMessage::Cursor {
        x: -5,
        y: 10,
        visible: true,
        shape_id: 3,
    };
    assert!(!cursor.is_urgent() && cursor.fits_datagram());
    assert_eq!(control_datagram(&cursor), None);
    let datagram = control_datagram_tagged(&cursor, 1234).expect("fits");
    assert_eq!(parse_control_datagram_tagged(&datagram), Ok((1234, cursor)));
}

fn assert_follows_and_stream_only(previous: &ControlMessage, message: &ControlMessage) {
    let previous = postcard::to_allocvec(previous).expect("encode");
    let body = postcard::to_allocvec(message).expect("encode");
    assert_eq!(body[0], previous[0] + 1);
    assert!(!message.is_urgent() && !message.fits_datagram());
    assert_eq!(control_datagram_tagged(message, 0), None);
    assert_eq!(&decode::<ControlMessage>(&body).expect("decode"), message);
}

#[test]
fn rumble_goes_last_and_only_by_the_stream() {
    let rumble = ControlMessage::GamepadRumble {
        slot: 2,
        strong: u16::MAX,
        weak: 0x1234,
    };
    assert_follows_and_stream_only(&ControlMessage::HandoffCancel, &rumble);
}

#[test]
fn video_paused_goes_last_and_only_by_the_stream() {
    let rumble = ControlMessage::GamepadRumble {
        slot: 1,
        strong: 0,
        weak: 0,
    };
    for paused in [true, false] {
        assert_follows_and_stream_only(&rumble, &ControlMessage::VideoPaused { paused });
    }
}

#[test]
fn gamepad_status_goes_last_and_only_by_the_stream() {
    let paused = ControlMessage::VideoPaused { paused: true };
    for state in [
        PadState::Ready,
        PadState::Paused,
        PadState::Failed("no permission on /dev/uinput".to_owned()),
    ] {
        let message = ControlMessage::GamepadStatus {
            slot: 2,
            state,
            note: Some("its descriptor does not declare a gamepad".to_owned()),
        };
        assert_follows_and_stream_only(&paused, &message);
    }
}

#[test]
fn display_text_is_one_clean_line() {
    assert_eq!(
        display_text("Sample\u{202e} game\n\tpad\u{0}\u{200b}", 64),
        "Sample game  pad"
    );
    assert_eq!(display_text("añil", 2), "a");
    assert_eq!(display_text("añil", 3), "añ");
    assert_eq!(display_text("pad", 0), "");
}
