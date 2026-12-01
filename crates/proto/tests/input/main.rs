use coroom_proto::input::*;
use coroom_proto::media::{ObjectHeader, Track};

mod limits;
mod props;
mod strategies;

#[test]
fn the_stale_threshold_follows_the_keepalive() {
    assert_eq!(STALE_AFTER, KEEPALIVE_PRESSED * STALE_KEEPALIVES);
    assert!(KEEPALIVE_PRESSED < KEEPALIVE_IDLE);
    let mut state = InputState::default();
    assert!(!state.any_pressed());
    state.apply(&InputEvent::GamepadConnected {
        slot: 1,
        kind: GamepadKind::Xbox,
    });
    assert!(!state.any_pressed(), "a gamepad at rest is nothing pressed");
    state.apply(&InputEvent::GamepadAxis {
        slot: 1,
        axis: GamepadAxis::LeftX,
        value: 5,
    });
    assert!(state.any_pressed());
    state.release_all();
    assert!(!state.any_pressed());
    state.apply(&InputEvent::MouseButton {
        button: MouseButton::Left,
        pressed: true,
    });
    assert!(state.any_pressed());
}

#[test]
fn input_datagrams_are_told_apart_from_media() {
    let media = ObjectHeader {
        track: Track::Video,
        flags: ObjectHeader::LAST_OBJECT,
        group: 1,
        object: 0,
        object_count: 1,
        payload_len: 0,
        epoch_hint: 0,
    };
    assert!(!is_input_datagram(&media.to_bytes()));
    assert_eq!(
        parse_datagram(&media.to_bytes()),
        Err(InputWireError::NotInput)
    );
    assert!(is_input_datagram(&datagram_header(7)));
    assert_eq!(
        parse_datagram(&datagram_header(7)[..5]),
        Err(InputWireError::Truncated)
    );
}

#[test]
fn stream_preamble_and_frames_are_checked() {
    assert_eq!(
        parse_stream_preamble(stream_preamble(0xdead_beef)),
        Ok(0xdead_beef)
    );
    assert_eq!(
        parse_stream_preamble([9, 0, 0, 0, 0]),
        Err(InputWireError::UnsupportedVersion(9))
    );
    assert!(stream_frame(&[]).is_err());
    assert!(stream_frame(&vec![0; MAX_STREAM_FRAME + 1]).is_err());
    let mut frames = StreamFrames::new();
    frames.extend(&[0, 0]);
    assert_eq!(frames.next_frame(), Err(InputWireError::BadFrameLength(0)));
}

#[test]
fn classes_follow_the_permissions() {
    assert_eq!(
        InputEvent::Key {
            code: 30,
            pressed: true
        }
        .class(),
        EventClass::KeyboardMouse
    );
    assert_eq!(
        InputEvent::GamepadAxis {
            slot: 2,
            axis: GamepadAxis::LeftX,
            value: 5
        }
        .class(),
        EventClass::Gamepad(2)
    );
    assert_eq!(InputEvent::ReleaseAll.class(), EventClass::Control);
    assert_eq!(
        InputEvent::Text { ch: 'ñ' }.class(),
        EventClass::KeyboardMouse
    );
    assert!(!InputEvent::Text { ch: 'ñ' }.is_continuous());
    assert!(InputEvent::MouseMove { dx: 1, dy: 1 }.is_continuous());
    assert!(!InputEvent::Wheel { dx: 0, dy: 120 }.is_continuous());
}

#[test]
fn sequences_wrap_around() {
    assert!(seq_after(1, 0));
    assert!(!seq_after(0, 1));
    assert!(!seq_after(5, 5));
    assert!(seq_after(0, u32::MAX));
    assert!(seq_after(10, u32::MAX - 10));
}
