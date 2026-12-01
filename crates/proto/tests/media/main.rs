use coroom_proto::media::{ObjectHeader, ProtoError, Track};

mod props;

fn header() -> ObjectHeader {
    ObjectHeader {
        track: Track::Video,
        flags: ObjectHeader::KEYFRAME | ObjectHeader::LAST_OBJECT,
        group: 0x0102_0304,
        object: 2,
        object_count: 3,
        payload_len: 100,
        epoch_hint: 0x0A0B,
    }
}

#[test]
fn layout_is_big_endian() {
    let bytes = header().to_bytes();
    assert_eq!(
        bytes,
        [2, 0, 3, 0, 1, 2, 3, 4, 0, 2, 0, 3, 0, 100, 0x0A, 0x0B],
        "fixed 16-byte layout"
    );
    assert!(header().is_keyframe());
    assert!(header().is_last_object());
    assert!(!header().is_repair());
}

#[test]
fn sizes_match_the_contract() {
    assert_eq!(ObjectHeader::LEN, 16);
    assert_eq!(ObjectHeader::MAX_PACKET, 1200);
    assert_eq!(ObjectHeader::MAX_PAYLOAD, 1184);
}

#[test]
fn track_ids_match_the_contract() {
    let ids: Vec<u8> = Track::ALL.iter().map(|track| track.id()).collect();
    assert_eq!(ids, [0, 1, 2, 3, 4, 5]);
    for track in Track::ALL {
        assert_eq!(Track::from_id(track.id()), Some(track));
    }
    assert_eq!(Track::from_id(6), None);
}

#[test]
fn invalid_fields_are_rejected() {
    let mut zero = header();
    zero.object_count = 0;
    zero.object = 0;
    assert_eq!(
        ObjectHeader::parse(&zero.to_bytes()),
        Err(ProtoError::ZeroObjectCount)
    );

    let mut out_of_range = header();
    out_of_range.object = 3;
    assert_eq!(
        ObjectHeader::parse(&out_of_range.to_bytes()),
        Err(ProtoError::ObjectIndexOutOfRange { index: 3, count: 3 })
    );

    let mut not_last = header();
    not_last.object = 1;
    assert!(matches!(
        ObjectHeader::parse(&not_last.to_bytes()),
        Err(ProtoError::Inconsistent(_))
    ));

    let mut repair_last = header();
    repair_last.flags |= ObjectHeader::REPAIR;
    assert!(matches!(
        ObjectHeader::parse(&repair_last.to_bytes()),
        Err(ProtoError::Inconsistent(_))
    ));

    let mut too_large = header();
    too_large.payload_len = 1185;
    assert_eq!(
        ObjectHeader::parse(&too_large.to_bytes()),
        Err(ProtoError::PayloadTooLarge(1185))
    );

    assert_eq!(
        ObjectHeader::parse(&[2, 0, 0]),
        Err(ProtoError::Truncated {
            needed: 16,
            available: 3
        })
    );
}

#[test]
fn repair_objects_may_use_any_index() {
    let repair = ObjectHeader {
        flags: ObjectHeader::REPAIR,
        object: 40,
        ..header()
    };
    assert_eq!(ObjectHeader::parse(&repair.to_bytes()), Ok(repair));
}
