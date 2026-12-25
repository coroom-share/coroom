use coroom_proto::blob::{
    BLOB_FRAME_MAX, BLOB_ID_LEN, BLOB_MAX_LEN, BlobRefusal, BlobReply, BlobRequest,
};
use coroom_proto::codec::{CodecError, FrameBuffer, PREFIX_LEN, decode, encode};
use coroom_proto::control::{CHAT_ANIMATION_MAX_BYTES, CHAT_IMAGE_ID_LEN, CHAT_TAG_LEN};
use proptest::prelude::*;

const REFUSALS: [BlobRefusal; 6] = [
    BlobRefusal::NotAllowed,
    BlobRefusal::TooLarge,
    BlobRefusal::Busy,
    BlobRefusal::Full,
    BlobRefusal::Unknown,
    BlobRefusal::Duplicate,
];

fn request() -> impl Strategy<Value = BlobRequest> {
    prop_oneof![
        (any::<[u8; BLOB_ID_LEN]>(), any::<u32>())
            .prop_map(|(id, len)| BlobRequest::Put { id, len }),
        any::<[u8; BLOB_ID_LEN]>().prop_map(|id| BlobRequest::Get { id }),
    ]
}

fn reply() -> impl Strategy<Value = BlobReply> {
    prop_oneof![
        Just(BlobReply::Stored),
        any::<u32>().prop_map(|len| BlobReply::Found { len }),
        prop::sample::select(REFUSALS.to_vec()).prop_map(BlobReply::Refused),
    ]
}

proptest! {
    #[test]
    fn requests_and_replies_round_trip_within_the_frame_limit(
        request in request(),
        reply in reply()
    ) {
        let mut buffer = FrameBuffer::with_max(BLOB_FRAME_MAX);
        let framed = encode(&request).expect("encode");
        prop_assert!(framed.len() <= BLOB_FRAME_MAX + PREFIX_LEN);
        buffer.extend(&framed);
        prop_assert_eq!(buffer.next_message::<BlobRequest>(), Ok(Some(request)));
        let framed = encode(&reply).expect("encode");
        prop_assert!(framed.len() <= BLOB_FRAME_MAX + PREFIX_LEN);
        buffer.extend(&framed);
        prop_assert_eq!(buffer.next_message::<BlobReply>(), Ok(Some(reply)));
        prop_assert_eq!(buffer.pending(), 0);
    }

    #[test]
    fn garbage_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..48)) {
        let _ = decode::<BlobRequest>(&bytes);
        let _ = decode::<BlobReply>(&bytes);
    }
}

#[test]
fn blob_limits_follow_the_chat_image_limits() {
    assert_eq!(BLOB_ID_LEN, CHAT_IMAGE_ID_LEN);
    assert_eq!(
        BLOB_MAX_LEN as usize,
        CHAT_ANIMATION_MAX_BYTES + CHAT_TAG_LEN
    );
    let id = [7; BLOB_ID_LEN];
    assert!(BlobRequest::Get { id }.within_limits());
    assert!(BlobRequest::Put { id, len: 1 }.within_limits());
    assert!(
        BlobRequest::Put {
            id,
            len: BLOB_MAX_LEN
        }
        .within_limits()
    );
    assert!(!BlobRequest::Put { id, len: 0 }.within_limits());
    assert!(
        !BlobRequest::Put {
            id,
            len: BLOB_MAX_LEN + 1
        }
        .within_limits()
    );
    assert!(BlobReply::Stored.within_limits());
    assert!(BlobReply::Refused(BlobRefusal::Busy).within_limits());
    assert!(BlobReply::Found { len: BLOB_MAX_LEN }.within_limits());
    assert!(!BlobReply::Found { len: 0 }.within_limits());
    assert!(
        !BlobReply::Found {
            len: BLOB_MAX_LEN + 1
        }
        .within_limits()
    );
}

#[test]
fn a_frame_larger_than_the_blob_limit_is_rejected_at_its_prefix() {
    let mut buffer = FrameBuffer::with_max(BLOB_FRAME_MAX);
    buffer.extend(&(BLOB_FRAME_MAX as u32 + 1).to_be_bytes());
    assert_eq!(
        buffer.next_body(),
        Err(CodecError::TooLarge(BLOB_FRAME_MAX + 1))
    );
}

#[test]
fn every_refusal_has_its_own_sentence() {
    let mut seen = std::collections::BTreeSet::new();
    for refusal in REFUSALS {
        assert!(seen.insert(refusal.to_string()), "{refusal:?}");
    }
}
