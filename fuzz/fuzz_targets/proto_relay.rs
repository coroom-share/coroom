#![no_main]

use coroom_proto::relay::{DATA_HEADER, Frame, data_peer, is_relay_frame, set_data_peer};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some(frame) = Frame::parse(data) else {
        return;
    };
    assert!(
        is_relay_frame(data),
        "a relay frame never has the QUIC fixed bit"
    );
    let encoded = frame.encode();
    assert_eq!(Frame::parse(&encoded), Some(frame), "round trip");
    if let Frame::Data { peer, packet } = frame {
        assert_eq!(data_peer(data), Some(peer));
        assert_eq!(&encoded[DATA_HEADER..], packet);
        let mut rewritten = data.to_vec();
        set_data_peer(&mut rewritten, peer.wrapping_add(1));
        assert_eq!(data_peer(&rewritten), Some(peer.wrapping_add(1)));
    }
});
