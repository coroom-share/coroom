use coroom_transport::crypto::chat::{ChatKind, Sealed};
use coroom_transport::proto::control::{
    CHAT_HISTORY_SEALED_MAX, CHAT_MESSAGE_SEALED_MAX, CHAT_TAG_LEN, ControlMessage, SealedChat,
};

use super::super::SessionEvent;
use super::ChatLine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Opened {
    Message(ChatLine),
    History(Vec<ChatLine>),
    Clear,
}

impl Opened {
    pub(crate) fn into_event(self) -> SessionEvent {
        match self {
            Opened::Message(line) => SessionEvent::ChatMessage(line),
            Opened::History(messages) => SessionEvent::ChatHistory { messages },
            Opened::Clear => SessionEvent::ChatCleared,
        }
    }
}

pub(super) fn to_wire(sealed: Sealed) -> SealedChat {
    SealedChat {
        epoch: sealed.epoch,
        sender_leaf: sealed.sender_leaf,
        counter: sealed.counter,
        ciphertext: sealed.ciphertext,
    }
}

pub(super) fn from_wire(sealed: &SealedChat) -> Sealed {
    Sealed {
        epoch: sealed.epoch,
        sender_leaf: sealed.sender_leaf,
        counter: sealed.counter,
        ciphertext: sealed.ciphertext.clone(),
    }
}

pub(crate) fn kind_of(message: &ControlMessage) -> Option<(ChatKind, &SealedChat)> {
    match message {
        ControlMessage::Chat(sealed) => Some((ChatKind::Message, sealed)),
        ControlMessage::ChatHistory(sealed) => Some((ChatKind::History, sealed)),
        ControlMessage::ChatClear(sealed) => Some((ChatKind::Clear, sealed)),
        _ => None,
    }
}

pub(super) fn wrap(kind: ChatKind, sealed: SealedChat) -> ControlMessage {
    match kind {
        ChatKind::Message => ControlMessage::Chat(sealed),
        ChatKind::History => ControlMessage::ChatHistory(sealed),
        ChatKind::Clear => ControlMessage::ChatClear(sealed),
    }
}

pub(super) fn sealed_max(kind: ChatKind) -> usize {
    match kind {
        ChatKind::Message => CHAT_MESSAGE_SEALED_MAX,
        ChatKind::History => CHAT_HISTORY_SEALED_MAX,
        ChatKind::Clear => CHAT_TAG_LEN,
    }
}
