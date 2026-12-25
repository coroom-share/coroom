use coroom_proto::codec::{MAX_MESSAGE_LEN, PREFIX_LEN, encode, encode_body};
use coroom_proto::control::{
    CHAT_ANIMATION_MAX_BYTES, CHAT_ANIMATION_MAX_PIXELS, CHAT_ENTRY_MAX_BYTES, CHAT_HISTORY_MAX,
    CHAT_HISTORY_SEALED_MAX, CHAT_IMAGE_ENTRY_MAX_BYTES, CHAT_IMAGE_MAX_BYTES,
    CHAT_IMAGE_MAX_PIXELS, CHAT_IMAGE_MAX_SIDE, CHAT_PREVIEW_MAX_BYTES, CHAT_PREVIEW_MAX_SIDE,
    CHAT_TAG_LEN, CHAT_TEXT_MAX_BYTES, CHAT_TEXT_MAX_CHARS, CURSOR_MAX_SIDE, ChatEntry, ChatImage,
    ChatImageFormat, ControlMessage, MEMBER_NAME_MAX, SealedChat, chat_text_within_limits,
};

fn largest_image() -> ChatImage {
    ChatImage {
        id: [0xff; 16],
        key: [0xff; 32],
        format: ChatImageFormat::Gif,
        width: 2048,
        height: 1024,
        sealed_len: (CHAT_ANIMATION_MAX_BYTES + CHAT_TAG_LEN) as u32,
        preview_width: CHAT_PREVIEW_MAX_SIDE,
        preview_height: CHAT_PREVIEW_MAX_SIDE,
        preview: vec![0xff; CHAT_PREVIEW_MAX_BYTES],
    }
}

#[test]
fn the_largest_chat_messages_fit() {
    let entry = ChatEntry {
        guest: u32::MAX,
        leaf: u32::MAX,
        name: "ñ".repeat(MEMBER_NAME_MAX / 2),
        text: "😀".repeat(CHAT_TEXT_MAX_BYTES / 4),
        at_unix_ms: u64::MAX,
        image: Some(largest_image()),
    };
    assert!(entry.within_limits());
    let image = encode_body(&entry.image).expect("fits");
    assert!(image.len() <= CHAT_IMAGE_ENTRY_MAX_BYTES, "{}", image.len());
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

#[test]
fn chat_images_keep_to_their_limits() {
    let image = largest_image();
    assert!(image.within_limits());
    assert_eq!(
        image.width as u32 * image.height as u32,
        CHAT_ANIMATION_MAX_PIXELS
    );
    let still = ChatImage {
        format: ChatImageFormat::Png,
        width: 2048,
        height: 2048,
        sealed_len: (CHAT_IMAGE_MAX_BYTES + CHAT_TAG_LEN) as u32,
        ..image.clone()
    };
    assert!(still.within_limits());
    assert_eq!(
        still.width as u32 * still.height as u32,
        CHAT_IMAGE_MAX_PIXELS
    );
    let out_of_limits = [
        ChatImage {
            width: 2049,
            ..image.clone()
        },
        ChatImage {
            sealed_len: image.sealed_len + 1,
            ..image.clone()
        },
        ChatImage {
            sealed_len: still.sealed_len + 1,
            ..still.clone()
        },
        ChatImage {
            height: 2049,
            ..still.clone()
        },
        ChatImage {
            width: CHAT_IMAGE_MAX_SIDE + 1,
            height: 1,
            ..still.clone()
        },
        ChatImage {
            width: 0,
            ..still.clone()
        },
        ChatImage {
            sealed_len: CHAT_TAG_LEN as u32,
            ..still.clone()
        },
        ChatImage {
            preview_width: CHAT_PREVIEW_MAX_SIDE + 1,
            ..still.clone()
        },
        ChatImage {
            preview_height: 0,
            ..still.clone()
        },
        ChatImage {
            preview: vec![0; CHAT_PREVIEW_MAX_BYTES - 1],
            ..still.clone()
        },
    ];
    for image in out_of_limits {
        assert!(!image.within_limits(), "{image:?}");
    }
    let entry = ChatEntry {
        guest: 1,
        leaf: 1,
        name: String::new(),
        text: String::new(),
        at_unix_ms: 0,
        image: Some(ChatImage { width: 0, ..still }),
    };
    assert!(!entry.within_limits());
}

#[test]
fn the_key_of_a_chat_image_is_never_printed() {
    let image = ChatImage {
        key: [0xab; 32],
        ..largest_image()
    };
    let printed = format!("{image:?}");
    assert!(!printed.contains("key"), "{printed}");
    assert!(!printed.contains("171, 171"), "{printed}");
    assert!(printed.contains("Gif"), "{printed}");
}

#[test]
fn image_formats_know_their_limits_and_names() {
    for format in ChatImageFormat::ALL {
        let animated = format == ChatImageFormat::Gif;
        assert_eq!(format.animated(), animated);
        let (bytes, pixels) = if animated {
            (CHAT_ANIMATION_MAX_BYTES, CHAT_ANIMATION_MAX_PIXELS)
        } else {
            (CHAT_IMAGE_MAX_BYTES, CHAT_IMAGE_MAX_PIXELS)
        };
        assert_eq!(format.max_bytes(), bytes);
        assert_eq!(format.max_pixels(), pixels);
        assert!(!format.extension().is_empty());
        assert!(!format.to_string().is_empty());
    }
    assert_eq!(ChatImageFormat::Jpeg.extension(), "jpg");
    assert_eq!(ChatImageFormat::Gif.to_string(), "GIF");
}
