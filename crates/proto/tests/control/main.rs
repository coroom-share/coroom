use coroom_proto::codec::{FrameBuffer, PREFIX_LEN, decode, encode, encode_body};
use coroom_proto::control::{ChatEntry, ControlMessage};
use proptest::prelude::*;

mod chat;
mod datagram;
mod strategy;

proptest! {
    #[test]
    fn control_messages_round_trip(message in strategy::message()) {
        let framed = encode(&message).expect("encode");
        let mut buffer = FrameBuffer::new();
        buffer.extend(&framed);
        prop_assert_eq!(buffer.next_message::<ControlMessage>(), Ok(Some(message)));
    }

    #[test]
    fn garbage_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..128)) {
        let _ = decode::<ControlMessage>(&bytes);
        let _ = decode::<ChatEntry>(&bytes);
        let _ = decode::<Vec<ChatEntry>>(&bytes);
    }

    #[test]
    fn chat_entries_and_histories_round_trip(
        entries in prop::collection::vec(strategy::chat_entry(), 0..8)
    ) {
        for entry in &entries {
            let body = encode_body(entry).expect("encode");
            prop_assert_eq!(&decode::<ChatEntry>(&body).expect("decode"), entry);
        }
        let body = encode_body(&entries).expect("encode");
        prop_assert_eq!(decode::<Vec<ChatEntry>>(&body).expect("decode"), entries);
    }

    #[test]
    fn truncated_messages_are_rejected(message in strategy::message()) {
        let framed = encode(&message).expect("encode");
        let body = &framed[PREFIX_LEN..];
        prop_assume!(body.len() > 1);
        prop_assert!(decode::<ControlMessage>(&body[..body.len() - 1]).is_err());
    }
}
