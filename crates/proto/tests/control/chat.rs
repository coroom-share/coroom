use coroom_proto::codec::{MAX_MESSAGE_LEN, PREFIX_LEN, encode, encode_body};
use coroom_proto::control::{
    CHAT_ENTRY_MAX_BYTES, CHAT_HISTORY_MAX, CHAT_HISTORY_SEALED_MAX, CHAT_TAG_LEN,
    CHAT_TEXT_MAX_BYTES, CHAT_TEXT_MAX_CHARS, CURSOR_MAX_SIDE, ChatEntry, ControlMessage,
    MEMBER_NAME_MAX, SealedChat, chat_text_within_limits,
};

#[test]
fn the_largest_chat_messages_fit() {
    let entry = ChatEntry {
        guest: u32::MAX,
        leaf: u32::MAX,
        name: "ñ".repeat(MEMBER_NAME_MAX / 2),
        text: "😀".repeat(CHAT_TEXT_MAX_BYTES / 4),
        at_unix_ms: u64::MAX,
    };
    assert!(entry.within_limits());
    assert_eq!(entry.text.chars().count(), CHAT_TEXT_MAX_CHARS);
    let body = encode_body(&entry).expect("fits");
    assert!(body.len() <= CHAT_ENTRY_MAX_BYTES, "{}", body.len());
    let history = vec![entry.clone(); CHAT_HISTORY_MAX];
    assert!(ChatEntry::history_within_limits(&history));
    let body = encode_body(&history).expect("fits");
    assert!(body.len() + CHAT_TAG_LEN <= CHAT_HISTORY_SEALED_MAX);
    let message = ControlMessage::ChatHistory(SealedChat {
        epoch: u64::MAX,
        sender_leaf: u32::MAX,
        counter: u64::MAX,
        ciphertext: vec![0xa5; CHAT_HISTORY_SEALED_MAX],
    });
    let framed = encode(&message).expect("fits");
    assert!(framed.len() <= MAX_MESSAGE_LEN + PREFIX_LEN);
    let too_long = ChatEntry {
        text: "a".repeat(CHAT_TEXT_MAX_CHARS + 1),
        ..entry.clone()
    };
    assert!(!too_long.within_limits());
    assert!(!chat_text_within_limits(
        &"a".repeat(CHAT_TEXT_MAX_BYTES + 1)
    ));
    assert!(!ChatEntry::history_within_limits(&vec![
        entry;
        CHAT_HISTORY_MAX + 1
    ]));
}

#[test]
fn the_largest_cursor_shape_fits_in_a_message() {
    let side = usize::from(CURSOR_MAX_SIDE);
    let message = ControlMessage::CursorShape {
        shape_id: u64::MAX,
        width: CURSOR_MAX_SIDE,
        height: CURSOR_MAX_SIDE,
        hotspot_x: CURSOR_MAX_SIDE - 1,
        hotspot_y: CURSOR_MAX_SIDE - 1,
        rgba: vec![0xff; side * side * 4],
    };
    let framed = encode(&message).expect("fits");
    assert!(framed.len() <= MAX_MESSAGE_LEN + PREFIX_LEN);
}
