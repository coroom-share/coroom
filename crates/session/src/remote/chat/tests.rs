mod epochs;
mod exchange;
mod image_rules;
mod images;
mod rate;
mod text;

use coroom_transport::crypto::chat::ChatKey;
use coroom_transport::proto::control::{
    CHAT_TAG_LEN, ChatImage, ChatImageFormat, ControlMessage, SealedChat,
};

use super::ChatState;

fn key(epoch: u64) -> ChatKey {
    ChatKey::new(epoch, [epoch as u8; 32])
}

fn sealed_of(message: ControlMessage) -> SealedChat {
    match message {
        ControlMessage::Chat(sealed)
        | ControlMessage::ChatHistory(sealed)
        | ControlMessage::ChatClear(sealed) => sealed,
        other => panic!("not a chat message: {other:?}"),
    }
}

fn pair() -> (ChatState, ChatState) {
    let mut host = ChatState::default();
    let mut guest = ChatState::default();
    host.install(key(3), true).expect("key");
    guest.install(key(3), true).expect("key");
    guest.add_own_guest(7);
    (host, guest)
}

fn image(n: u8, bytes: u32) -> ChatImage {
    ChatImage {
        id: [n; 16],
        key: [n ^ 0x55; 32],
        format: ChatImageFormat::Png,
        width: 1280,
        height: 720,
        sealed_len: bytes + CHAT_TAG_LEN as u32,
        preview_width: 16,
        preview_height: 9,
        preview: vec![n; 16 * 9 * 3],
    }
}
