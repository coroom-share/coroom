use coroom_proto::media::{ObjectHeader, ProtoError, Track};
use proptest::prelude::*;

fn track() -> impl Strategy<Value = Track> {
    prop::sample::select(Track::ALL.to_vec())
}

fn source_header() -> impl Strategy<Value = ObjectHeader> {
    (
        track(),
        any::<bool>(),
        any::<u32>(),
        1..=u16::MAX,
        0..=ObjectHeader::MAX_PAYLOAD as u16,
        any::<u16>(),
    )
        .prop_flat_map(|(track, keyframe, group, count, payload_len, epoch)| {
            (0..count).prop_map(move |object| {
                let mut flags = if keyframe { ObjectHeader::KEYFRAME } else { 0 };
                if object + 1 == count {
                    flags |= ObjectHeader::LAST_OBJECT;
                }
                ObjectHeader {
                    track,
                    flags,
                    group,
                    object,
                    object_count: count,
                    payload_len,
                    epoch_hint: epoch,
                }
            })
        })
}

fn repair_header() -> impl Strategy<Value = ObjectHeader> {
    (
        track(),
        any::<bool>(),
        any::<u32>(),
        any::<u16>(),
        1..=u16::MAX,
        0..=ObjectHeader::MAX_PAYLOAD as u16,
        any::<u16>(),
    )
        .prop_map(
            |(track, keyframe, group, object, count, payload_len, epoch)| ObjectHeader {
                track,
                flags: ObjectHeader::REPAIR | if keyframe { ObjectHeader::KEYFRAME } else { 0 },
                group,
                object,
                object_count: count,
                payload_len,
                epoch_hint: epoch,
            },
        )
}

#[test]
fn track_five_is_the_probe_and_six_is_unknown() {
    let header = ObjectHeader {
        track: Track::Video,
        flags: ObjectHeader::LAST_OBJECT,
        group: 0,
        object: 0,
        object_count: 1,
        payload_len: 0,
        epoch_hint: 0,
    };
    let mut bytes = header.to_bytes();
    bytes[1] = 5;
    assert_eq!(
        ObjectHeader::parse(&bytes),
        Ok(ObjectHeader {
            track: Track::Probe,
            ..header
        })
    );
    bytes[1] = 6;
    assert_eq!(
        ObjectHeader::parse(&bytes),
        Err(ProtoError::UnknownTrack(6))
    );
}

proptest! {
    #[test]
    fn source_headers_round_trip(header in source_header()) {
        let bytes = header.to_bytes();
        prop_assert_eq!(ObjectHeader::parse(&bytes), Ok(header));
        prop_assert_eq!(bytes[0], ObjectHeader::VERSION);
        prop_assert_eq!(bytes[3], 0);
    }

    #[test]
    fn repair_headers_round_trip(header in repair_header()) {
        prop_assert_eq!(ObjectHeader::parse(&header.to_bytes()), Ok(header));
    }

    #[test]
    fn datagrams_round_trip(header in source_header(), seed in any::<u8>()) {
        let payload: Vec<u8> = (0..header.payload_len).map(|i| (i as u8) ^ seed).collect();
        let mut datagram = header.to_bytes().to_vec();
        datagram.extend_from_slice(&payload);
        let (parsed, body) = ObjectHeader::parse_datagram(&datagram).expect("datagram");
        prop_assert_eq!(parsed, header);
        prop_assert_eq!(body, &payload[..]);
        datagram.push(0);
        prop_assert!(ObjectHeader::parse_datagram(&datagram).is_err());
    }

    #[test]
    fn any_other_version_is_rejected(header in source_header(), version in any::<u8>()) {
        prop_assume!(version != ObjectHeader::VERSION);
        let mut bytes = header.to_bytes();
        bytes[0] = version;
        prop_assert_eq!(
            ObjectHeader::parse(&bytes),
            Err(ProtoError::UnsupportedVersion(version))
        );
    }

    #[test]
    fn unknown_tracks_are_rejected(header in source_header(), id in 6u8..) {
        let mut bytes = header.to_bytes();
        bytes[1] = id;
        prop_assert_eq!(ObjectHeader::parse(&bytes), Err(ProtoError::UnknownTrack(id)));
    }

    #[test]
    fn unknown_flags_are_rejected(header in source_header(), extra in 3u8..8) {
        let mut bytes = header.to_bytes();
        bytes[2] |= 1 << extra;
        prop_assert!(matches!(ObjectHeader::parse(&bytes), Err(ProtoError::UnknownFlags(_))));
    }

    #[test]
    fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..64)) {
        let _ = ObjectHeader::parse(&bytes);
        let _ = ObjectHeader::parse_datagram(&bytes);
    }
}
