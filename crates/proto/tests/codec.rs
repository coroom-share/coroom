use coroom_proto::codec::*;

#[test]
fn messages_survive_arbitrary_chunking() {
    let messages: Vec<(u32, String)> = (0..20).map(|i| (i, "x".repeat(i as usize))).collect();
    let mut stream = Vec::new();
    for message in &messages {
        stream.extend(encode(message).expect("encode"));
    }
    for chunk in [1, 3, 7, 1000] {
        let mut buffer = FrameBuffer::new();
        let mut decoded = Vec::new();
        for part in stream.chunks(chunk) {
            buffer.extend(part);
            while let Some(message) = buffer.next_message::<(u32, String)>().expect("message") {
                decoded.push(message);
            }
        }
        assert_eq!(decoded, messages);
        assert_eq!(buffer.pending(), 0);
    }
}

#[test]
fn oversized_prefixes_are_rejected() {
    let mut buffer = FrameBuffer::new();
    buffer.extend(&((MAX_MESSAGE_LEN as u32) + 1).to_be_bytes());
    assert!(matches!(buffer.next_body(), Err(CodecError::TooLarge(_))));
}

#[test]
fn a_smaller_limit_rejects_the_prefix_before_the_body() {
    let mut buffer = FrameBuffer::with_max(16);
    buffer.extend(&17u32.to_be_bytes());
    assert_eq!(buffer.next_body(), Err(CodecError::TooLarge(17)));
    let mut buffer = FrameBuffer::with_max(usize::MAX);
    assert_eq!(buffer.max(), MAX_MESSAGE_LEN);
    buffer.extend(&encode(&"hello").expect("encode"));
    assert!(buffer.next_message::<String>().expect("message").is_some());
}

#[test]
fn trailing_bytes_are_rejected() {
    let mut body = postcard::to_stdvec(&7u32).expect("postcard");
    body.push(0);
    assert!(decode::<u32>(&body).is_err());
}
