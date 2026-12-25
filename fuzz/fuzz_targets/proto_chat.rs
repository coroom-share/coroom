#![no_main]

use coroom_fuzz::Bytes;
use coroom_proto::blob::{BLOB_FRAME_MAX, BlobReply, BlobRequest};
use coroom_proto::codec::{self, PREFIX_LEN};
use coroom_proto::control::{
    CHAT_ENTRY_MAX_BYTES, CHAT_HISTORY_MAX, CHAT_HISTORY_SEALED_MAX, ChatEntry,
};
use libfuzzer_sys::fuzz_target;
use serde::Serialize;
use serde::de::DeserializeOwned;

fn frame<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(data: &[u8]) -> Option<T> {
    let (prefix, rest) = data.split_first_chunk::<PREFIX_LEN>()?;
    let len = codec::body_len_within(*prefix, BLOB_FRAME_MAX).ok()?;
    let message: T = codec::decode(rest.get(..len)?).ok()?;
    let again = codec::encode(&message).expect("encodes again");
    assert!(again.len() <= PREFIX_LEN + BLOB_FRAME_MAX);
    let decoded: T = codec::decode(&again[PREFIX_LEN..]).expect("and decodes back");
    assert_eq!(decoded, message);
    Some(message)
}

fn entry_fits(entry: &ChatEntry) {
    if entry.within_limits() {
        let body = codec::encode_body(entry).expect("encodes again");
        assert!(body.len() <= CHAT_ENTRY_MAX_BYTES, "{}", body.len());
        let decoded: ChatEntry = codec::decode(&body).expect("and decodes back");
        assert_eq!(&decoded, entry);
    }
}

fuzz_target!(|data: &[u8]| {
    let mut input = Bytes::new(data);
    match input.u8() % 4 {
        0 => {
            if let Some(request) = frame::<BlobRequest>(input.rest()) {
                let _ = request.within_limits();
            }
        }
        1 => {
            if let Some(reply) = frame::<BlobReply>(input.rest()) {
                let _ = reply.within_limits();
                let _ = format!("{reply:?}");
            }
        }
        2 => {
            if let Ok(entry) = codec::decode::<ChatEntry>(input.rest()) {
                entry_fits(&entry);
                let _ = format!("{entry:?}");
            }
        }
        _ => {
            let body = input.rest();
            if body.len() > CHAT_HISTORY_SEALED_MAX {
                return;
            }
            if let Ok(entries) = codec::decode::<Vec<ChatEntry>>(body)
                && ChatEntry::history_within_limits(&entries)
            {
                assert!(entries.len() <= CHAT_HISTORY_MAX);
                entries.iter().for_each(entry_fits);
                let body = codec::encode_body(&entries).expect("encodes again");
                assert!(body.len() <= CHAT_HISTORY_SEALED_MAX);
            }
        }
    }
});
