#![no_main]

use coroom_fuzz::Bytes;
use coroom_proto::codec::{self, FrameBuffer, MAX_MESSAGE_LEN, PREFIX_LEN};
use coroom_proto::control::ControlMessage;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut input = Bytes::new(data);
    let mut buffer = FrameBuffer::new();
    while !input.is_empty() {
        buffer.extend(input.chunk());
        loop {
            match buffer.next_message::<ControlMessage>() {
                Ok(Some(message)) => {
                    let frame = codec::encode(&message).expect("encodes again");
                    let decoded: ControlMessage =
                        codec::decode(&frame[PREFIX_LEN..]).expect("and decodes back");
                    assert_eq!(decoded, message);
                }
                Ok(None) => break,
                Err(_) => return,
            }
        }
        assert!(buffer.pending() <= PREFIX_LEN + MAX_MESSAGE_LEN + usize::from(u16::MAX));
    }
});
