use coroom_session::transport::proto::blob::{BlobRefusal, BlobReply, BlobRequest};
use coroom_session::transport::proto::codec;
use coroom_session::transport::proto::control::{
    CHAT_TAG_LEN, ChatEntry, ChatImage, ChatImageFormat,
};

use crate::common::{Seeds, prefixed};

fn entry(n: u8, image: bool) -> ChatEntry {
    ChatEntry {
        guest: u32::from(n),
        leaf: u32::from(n) + 1,
        name: format!("Player {n}"),
        text: if image {
            String::new()
        } else {
            "shall we start? 🎮".to_owned()
        },
        at_unix_ms: 1_792_098_120_000 + u64::from(n),
        image: image.then(|| ChatImage {
            id: [n; 16],
            key: [n ^ 0x5a; 32],
            format: ChatImageFormat::ALL[usize::from(n) % ChatImageFormat::ALL.len()],
            width: 1280,
            height: 720,
            sealed_len: 90_000 + CHAT_TAG_LEN as u32,
            preview_width: 16,
            preview_height: 9,
            preview: (0..16 * 9 * 3).map(|i| (i as u8).wrapping_mul(n)).collect(),
        }),
    }
}

pub fn chat(seeds: &mut Seeds) {
    let frames = [
        (
            "put",
            codec::encode(&BlobRequest::Put {
                id: [7; 16],
                len: 90_016,
            }),
        ),
        ("get", codec::encode(&BlobRequest::Get { id: [7; 16] })),
    ];
    for (name, frame) in frames {
        seeds.write("proto_chat", name, &prefixed(&[0], &frame.expect("frame")));
    }
    let replies = [
        ("stored", BlobReply::Stored),
        ("found", BlobReply::Found { len: 90_016 }),
        ("refused", BlobReply::Refused(BlobRefusal::Unknown)),
    ];
    for (name, reply) in replies {
        let frame = codec::encode(&reply).expect("frame");
        seeds.write("proto_chat", name, &prefixed(&[1], &frame));
    }
    for (name, image) in [("text", false), ("image", true)] {
        let body = codec::encode_body(&entry(3, image)).expect("entry");
        seeds.write("proto_chat", name, &prefixed(&[2], &body));
    }
    let history: Vec<ChatEntry> = (0..6).map(|n| entry(n, n % 2 == 1)).collect();
    let body = codec::encode_body(&history).expect("history");
    seeds.write("proto_chat", "history", &prefixed(&[3], &body));
}
