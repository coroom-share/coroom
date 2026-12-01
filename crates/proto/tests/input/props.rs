use coroom_proto::input::*;
use proptest::prelude::*;

use super::strategies::{event, events, pads, state};

fn assert_diff_reaches_target(from: &InputState, to: &InputState) -> Result<(), TestCaseError> {
    let mut state = from.clone();
    for event in from.diff(to) {
        state.apply(&event);
    }
    let mut expected = to.clone();
    if expected.absolute.is_none() {
        expected.absolute = from.absolute;
    }
    prop_assert_eq!(state, expected);
    prop_assert!(from.diff(from).is_empty(), "no change yields no events");
    Ok(())
}

#[test]
fn the_diff_keeps_a_known_absolute_position() {
    let from = InputState {
        absolute: Some((0, 0)),
        ..InputState::default()
    };
    assert_diff_reaches_target(&from, &InputState::default()).unwrap();
}

proptest! {
    #[test]
    fn packets_round_trip(seq in any::<u32>(), sent_us in any::<u32>(), queued_us in any::<u16>(), events in events(), edge_seq in any::<u16>(), state in state(), pads in pads()) {
        let packet = InputPacket { seq, sent_us, queued_us, events, edge_seq, state, pads };
        let bytes = packet.to_bytes().expect("serialize");
        prop_assert_eq!(InputPacket::from_bytes(&bytes), Ok(packet));
    }

    #[test]
    fn messages_round_trip(seq in any::<u32>(), pads in pads()) {
        let message = InputMessage { seq, pads };
        let bytes = message.to_bytes().expect("serialize");
        prop_assert_eq!(InputMessage::from_bytes(&bytes), Ok(message.clone()));
        if bytes.len() > 1 {
            prop_assert!(InputMessage::from_bytes(&bytes[..bytes.len() - 1]).is_err());
        }
    }

    #[test]
    fn applying_the_diff_reaches_the_target(from in state(), to in state()) {
        assert_diff_reaches_target(&from, &to)?;
    }

    #[test]
    fn states_stay_within_limits(state in state()) {
        prop_assert!(state.check().is_ok());
        prop_assert!(state.keys.len() <= MAX_PRESSED_KEYS);
    }

    #[test]
    fn events_round_trip_alone(event in event()) {
        let bytes = postcard::to_stdvec(&event).expect("serialize");
        prop_assert_eq!(postcard::take_from_bytes::<InputEvent>(&bytes).ok(), Some((event, &[][..])));
    }

    #[test]
    fn garbage_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..128)) {
        let _ = InputPacket::from_bytes(&bytes);
        let _ = InputMessage::from_bytes(&bytes);
        let _ = parse_datagram(&bytes);
        let mut frames = StreamFrames::new();
        frames.extend(&bytes);
        let _ = frames.next_frame();
    }

    #[test]
    fn datagram_headers_round_trip(key_id in any::<u32>(), body in prop::collection::vec(any::<u8>(), 0..64)) {
        let mut datagram = datagram_header(key_id).to_vec();
        datagram.extend_from_slice(&body);
        prop_assert!(is_input_datagram(&datagram));
        prop_assert_eq!(parse_datagram(&datagram), Ok((key_id, &body[..])));
    }

    #[test]
    fn stream_frames_survive_chunking(
        frames in prop::collection::vec(prop::collection::vec(any::<u8>(), 1..200), 1..10),
        chunk in 1usize..50,
    ) {
        let mut stream = Vec::new();
        for frame in &frames {
            stream.extend(stream_frame(frame).expect("frame"));
        }
        let mut buffer = StreamFrames::new();
        let mut out = Vec::new();
        for part in stream.chunks(chunk) {
            buffer.extend(part);
            while let Some(frame) = buffer.next_frame().expect("frame") {
                out.push(frame);
            }
        }
        prop_assert_eq!(out, frames);
        prop_assert_eq!(buffer.pending(), 0);
    }
}
