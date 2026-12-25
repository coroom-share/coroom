use coroom_session::remote::{ChatAuthor, ChatError, RoomMember};
use coroom_session::{GuestId, SessionError};

use std::sync::Arc;

use crossbeam_channel::bounded;
use iced_core::Size;

use super::*;
use crate::ui::app::tests::app;
use crate::ui::screens::guest;
use crate::ui::settings::SoundChoice;
use crate::ui::video::VideoFeed;

fn line(guest: u32, name: &str, text: &str, own: bool) -> ChatLine {
    ChatLine {
        author: ChatAuthor {
            guest,
            leaf: guest,
            name: name.into(),
        },
        text: text.into(),
        at_unix_ms: 1_792_098_120_000,
        own,
        image: None,
    }
}

fn guest_app() -> App {
    let mut app = app();
    app.chat.set_utc_offset(0, app.now);
    guest::start(&mut app, "K7Q2MZ".into());
    app.update(Message::Event(Event::GuestStarted(Ok(
        VideoFeed::detached(),
    ))));
    app.chat.set_utc_offset(0, app.now);
    app.update(Message::Event(Event::Guest(SessionEvent::Joined {
        host_name: "Bea".into(),
        host_fingerprint: "b7".repeat(32),
        safety_number: coroom_transport::crypto::SafetyNumber::between(&[1; 32], &[2; 32]),
    })));
    app.update(Message::Event(Event::Guest(SessionEvent::EpochChanged {
        epoch: 1,
    })));
    app
}

fn message(app: &mut App, line: ChatLine) -> Vec<Effect> {
    app.update(Message::Event(Event::Guest(SessionEvent::ChatMessage(
        line,
    ))))
}

fn type_text(app: &mut App, text: &str) {
    app.chat.draft = text_editor::Content::with_text(text);
}

mod focus;
mod messages;
mod pictures;
