use std::time::Duration;

use coroom_transport::proto::control::{CHAT_TEXT_MAX_BYTES, CHAT_TEXT_MAX_CHARS};

use super::super::{ChatAuthor, ChatError, ChatLine, validate_text};
use crate::remote::SessionEvent;

#[test]
fn chat_events_render_as_text() {
    let line = ChatLine {
        author: ChatAuthor {
            guest: 2,
            leaf: 1,
            name: "Bruno".into(),
        },
        text: "shall we start? 🎮".into(),
        at_unix_ms: 0,
        own: false,
        image: None,
    };
    assert_eq!(
        SessionEvent::ChatMessage(line.clone()).to_string(),
        "Bruno: shall we start? 🎮"
    );
    let mine = ChatLine {
        author: ChatAuthor {
            guest: 0,
            leaf: 0,
            name: String::new(),
        },
        own: true,
        ..line.clone()
    };
    assert_eq!(mine.to_string(), "You: shall we start? 🎮");
    assert_eq!(
        SessionEvent::ChatHistory {
            messages: vec![line.clone(), mine]
        }
        .to_string(),
        "Chat history (2 messages):\n  Bruno: shall we start? 🎮\n  You: shall we start? 🎮"
    );
    assert_eq!(
        SessionEvent::ChatHistory { messages: vec![] }.to_string(),
        "Chat history: empty."
    );
    assert_eq!(
        SessionEvent::ChatCleared.to_string(),
        "The host cleared the chat."
    );
    assert_eq!(
        SessionEvent::ChatRejected {
            reason: "Bruno is going too fast".into()
        }
        .to_string(),
        "Chat message discarded: Bruno is going too fast."
    );
    assert_eq!(
        crate::SessionError::Chat(ChatError::too_fast(Duration::from_millis(1_500))).to_string(),
        "You are going too fast: wait 2 s before sending another message (at most 10 every 10 s)."
    );
}

#[test]
fn texts_are_trimmed_and_checked() {
    assert_eq!(
        validate_text("  hi 👋\r\nhow are you  "),
        Ok("hi 👋\nhow are you".into())
    );
    assert_eq!(validate_text("👨‍👩‍👧 family"), Ok("👨‍👩‍👧 family".into()));
    assert_eq!(validate_text(" \n\t "), Err(ChatError::Empty));
    assert!(validate_text(&"a".repeat(CHAT_TEXT_MAX_CHARS)).is_ok());
    let long = validate_text(&"ñ".repeat(CHAT_TEXT_MAX_CHARS + 1)).unwrap_err();
    assert_eq!(long, ChatError::TooLong { chars: 2001 });
    let long = long.to_string();
    assert!(long.contains("at most 2000 characters"), "{long}");
    assert!(long.contains("2001"), "{long}");
    assert!(validate_text(&"😀".repeat(CHAT_TEXT_MAX_CHARS)).is_ok());
    assert!(validate_text(&"x".repeat(CHAT_TEXT_MAX_BYTES * 3)).is_err());
    assert_eq!(validate_text("hi\u{7}"), Err(ChatError::ControlCharacters));
    assert!(
        ChatError::ControlCharacters
            .to_string()
            .contains("control characters")
    );
    assert!(validate_text("a\tb").is_ok());
}
