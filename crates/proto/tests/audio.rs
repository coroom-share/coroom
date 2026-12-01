use coroom_proto::audio::*;
use coroom_proto::media::{ObjectHeader, Track};
use proptest::prelude::*;

proptest! {
    #[test]
    fn headers_round_trip(
        seq in any::<u32>(),
        capture_us in any::<u32>(),
        frames in 1u8..=MAX_FRAMES,
        flags in 0u8..=AudioHeader::KNOWN_FLAGS,
        payload in prop::collection::vec(any::<u8>(), 0..64),
    ) {
        let header = AudioHeader { seq, capture_us, frames, flags };
        let mut bytes = header.to_bytes().to_vec();
        bytes.extend_from_slice(&payload);
        let (parsed, rest) = AudioHeader::parse(&bytes).expect("header");
        prop_assert_eq!(parsed, header);
        prop_assert_eq!(rest, &payload[..]);
    }

    #[test]
    fn garbage_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..32)) {
        let _ = AudioHeader::parse(&bytes);
        let _ = split_redundant(AudioHeader::REDUNDANT, &bytes);
    }

    #[test]
    fn redundant_blocks_round_trip(
        blocks in prop::collection::vec(prop::collection::vec(any::<u8>(), 1..300), 0..=MAX_REDUNDANT),
        primary in prop::collection::vec(any::<u8>(), 1..300),
    ) {
        let slices: Vec<&[u8]> = blocks.iter().map(Vec::as_slice).collect();
        let mut body = Vec::new();
        write_redundant(&slices, &mut body);
        body.extend_from_slice(&primary);
        let flags = if slices.is_empty() { 0 } else { AudioHeader::REDUNDANT };
        let ((parsed, count), rest) = split_redundant(flags, &body).expect("split");
        prop_assert_eq!(&parsed[..count], &slices[..]);
        prop_assert_eq!(rest, &primary[..]);
    }
}

#[test]
fn malformed_redundancy_is_rejected() {
    let flags = AudioHeader::REDUNDANT;
    for body in [
        &[][..],
        &[0, 9][..],
        &[3, 0, 1, 0, 1, 0, 1, 7, 7, 7, 9][..],
        &[1, 0, 2, 7][..],
        &[1, 0, 0, 7][..],
        &[1, 0, 1, 7][..],
    ] {
        assert_eq!(
            split_redundant(flags, body).map(|(_, rest)| rest),
            Err(AudioHeaderError::BadRedundancy),
            "{body:?}"
        );
    }
    let ((blocks, count), rest) = split_redundant(flags, &[1, 0, 1, 7, 9]).expect("one block");
    assert_eq!((&blocks[..count], rest), (&[&[7u8][..]][..], &[9u8][..]));
    let ((_, none), plain) = split_redundant(0, &[1, 0, 1, 7, 9]).expect("no flag");
    assert_eq!((none, plain), (0, &[1u8, 0, 1, 7, 9][..]));
}

#[test]
fn audio_datagrams_are_recognised_by_their_track() {
    let header = object_header(Track::Voice, 9, 3, 1);
    let mut datagram = header.to_bytes().to_vec();
    datagram.extend_from_slice(&[1, 2, 3]);
    assert!(is_audio_datagram(&datagram));
    let (parsed, payload) = ObjectHeader::parse_datagram(&datagram).expect("object");
    assert_eq!((parsed.group, payload), (9, &[1u8, 2, 3][..]));
    let video = ObjectHeader {
        track: Track::Video,
        ..header
    };
    assert!(!is_audio_datagram(&video.to_bytes()));
    assert!(is_audio_datagram(
        &object_header(Track::Audio, 0, 0, 0).to_bytes()
    ));
    assert!(!is_audio_datagram(&[2]));
}

#[test]
fn layout_is_fixed() {
    let header = AudioHeader {
        seq: 0x0102_0304,
        capture_us: 0x0A0B_0C0D,
        frames: 1,
        flags: AudioHeader::FEC | AudioHeader::DTX,
    };
    assert_eq!(
        header.to_bytes(),
        [1, 2, 3, 4, 0x0A, 0x0B, 0x0C, 0x0D, 1, 3]
    );
    assert!(header.is_dtx());
    assert_eq!(
        AudioHeader::parse(&[0; 4]),
        Err(AudioHeaderError::Truncated(4))
    );
    let mut bad = header.to_bytes();
    bad[8] = 3;
    assert_eq!(
        AudioHeader::parse(&bad),
        Err(AudioHeaderError::BadFrames(3))
    );
    bad[8] = 1;
    bad[9] = 0x80;
    assert_eq!(
        AudioHeader::parse(&bad),
        Err(AudioHeaderError::UnknownFlags(0x80))
    );
}
