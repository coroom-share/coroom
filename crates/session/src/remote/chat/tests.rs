mod epochs;
mod exchange;
mod images;
mod rate;
mod text;

use coroom_transport::crypto::chat::ChatKey;
use coroom_transport::proto::control::{ControlMessage, SealedChat};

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
