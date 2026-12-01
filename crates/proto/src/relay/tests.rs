use super::*;
use proptest::prelude::*;

fn round_trip(frame: Frame<'_>) {
    let bytes = frame.encode();
    assert!(is_relay_frame(&bytes), "{frame:?}");
    assert_eq!(Frame::parse(&bytes), Some(frame));
}

proptest! {
    #[test]
    fn every_frame_round_trips(
        version in any::<u16>(),
        token_id in any::<[u8; TOKEN_ID_LEN]>(),
        cookie in any::<[u8; COOKIE_LEN]>(),
        mac in any::<[u8; MAC_LEN]>(),
        peer in any::<u32>(),
        lifetime_s in any::<u16>(),
        code in any::<u8>().prop_filter("known or not", |code| *code != 0),
        packet in proptest::collection::vec(any::<u8>(), 0..1500),
    ) {
        round_trip(Frame::Allocate { version, token_id });
        round_trip(Frame::Challenge { token_id, cookie });
        round_trip(Frame::Bind { version, token_id, cookie, mac });
        round_trip(Frame::Bound { cookie, peer, lifetime_s, mac });
        round_trip(Frame::Error(ErrorCode::from_byte(code)));
        round_trip(Frame::Data { peer, packet: &packet });
        round_trip(Frame::Refresh);
        round_trip(Frame::Refreshed);
    }

    #[test]
    fn parsing_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        let _ = Frame::parse(&bytes);
    }
}

#[test]
fn quic_packets_are_never_relay_frames() {
    for first in 0x40..=0xFFu8 {
        assert!(!is_relay_frame(&[first, 0, 0]));
    }
    assert!(!is_relay_frame(&[]));
}

#[test]
fn the_relay_never_answers_more_than_it_is_asked() {
    let allocate = Frame::Allocate {
        version: 1,
        token_id: [7; TOKEN_ID_LEN],
    }
    .encode();
    let challenge = Frame::Challenge {
        token_id: [7; TOKEN_ID_LEN],
        cookie: [9; COOKIE_LEN],
    }
    .encode();
    assert_eq!(allocate.len(), ALLOCATE_LEN);
    assert!(challenge.len() <= allocate.len());
    assert_eq!(Frame::parse(&allocate[..allocate.len() - 1]), None);
}

#[test]
fn the_data_peer_is_rewritten_in_place() {
    let mut frame = Frame::Data {
        peer: 3,
        packet: &[0x40, 1, 2],
    }
    .encode();
    assert_eq!(data_peer(&frame), Some(3));
    set_data_peer(&mut frame, 0);
    assert_eq!(
        Frame::parse(&frame),
        Some(Frame::Data {
            peer: 0,
            packet: &[0x40, 1, 2]
        })
    );
}
