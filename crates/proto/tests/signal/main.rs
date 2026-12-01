use coroom_proto::codec::{FrameBuffer, decode, encode};
use coroom_proto::signal::{ErrorCode, ROOM_CODE_ALPHABET, SignalMessage, is_valid_room_code};
use proptest::prelude::*;

mod strategy;

proptest! {
    #[test]
    fn signal_messages_round_trip(message in strategy::message()) {
        let framed = encode(&message).expect("encode");
        let mut buffer = FrameBuffer::new();
        buffer.extend(&framed);
        prop_assert_eq!(buffer.next_message::<SignalMessage>(), Ok(Some(message)));
    }

    #[test]
    fn garbage_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..256)) {
        let _ = decode::<SignalMessage>(&bytes);
    }
}

#[test]
fn auth_and_error_keep_their_wire_index() {
    let error = SignalMessage::Error {
        code: ErrorCode::ProtocolVersion,
        message: "x".to_owned(),
    };
    assert_eq!(
        postcard::to_stdvec(&error).expect("encodes"),
        [22, 1, 1, b'x']
    );
    let auth = SignalMessage::Auth {
        protocol_version: 1,
        token: String::new(),
        device_pk: [0; 32],
    };
    assert_eq!(postcard::to_stdvec(&auth).expect("encodes")[0], 0);
}

#[test]
fn room_code_alphabet_has_no_ambiguous_characters() {
    for ambiguous in *b"0O1I" {
        assert!(!ROOM_CODE_ALPHABET.contains(&ambiguous));
    }
    let unique: std::collections::HashSet<u8> = ROOM_CODE_ALPHABET.iter().copied().collect();
    assert_eq!(unique.len(), 32);
    assert!(is_valid_room_code("ABC234"));
    assert!(!is_valid_room_code("ABC23O"));
    assert!(!is_valid_room_code("ABC23"));
    assert!(!is_valid_room_code("abc234"));
}
