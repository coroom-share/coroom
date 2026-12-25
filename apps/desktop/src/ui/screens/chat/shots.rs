use std::time::Instant;

use coroom_session::remote::{ChatAuthor, ChatLine, SessionEvent};

use super::Entry;
use crate::ui::app::{App, Event, Message};

mod builders;
pub(crate) use builders::BUILDERS;

mod sending;
mod steps;

mod pictures;
use pictures::Sample;

pub(crate) const BASE_MS: u64 = 1_792_098_120_000;

pub(crate) fn line(guest: u32, name: &str, text: &str, minutes: u64, own: bool) -> ChatLine {
    ChatLine {
        author: ChatAuthor {
            guest,
            leaf: guest,
            name: name.to_owned(),
        },
        text: text.to_owned(),
        at_unix_ms: BASE_MS + minutes * 60_000,
        own,
        image: None,
    }
}

pub(crate) fn system(app: &mut App, line: &str, bold: &[&str], minutes: u64) {
    let at_unix_ms = BASE_MS + minutes * 60_000;
    let clock = crate::localtime::hhmm((at_unix_ms / 1000) as i64, 0);
    app.chat.push(Entry::System {
        seq: 0,
        spans: super::emphasize(line, bold),
        at_unix_ms,
        clock,
    });
}

pub(crate) fn conversation(app: &mut App) {
    app.chat.set_utc_offset(0, Instant::now());
    app.chat.entries.clear();
    system(app, t!("chat-you-joined-a-room"), &[], 0);
    let guest = |app: &mut App, line: ChatLine| {
        app.update(Message::Event(Event::Guest(SessionEvent::ChatMessage(
            line,
        ))));
    };
    guest(
        app,
        line(
            0,
            "Bea",
            crate::ui::shots::sample(
                "Hi, starting in 2 min, updating the game",
                "Buenas, arranco en 2 min, estoy actualizando el juego",
            ),
            0,
            false,
        ),
    );
    system(
        app,
        &t!("chat-name-joined-a-room", name = "Carla"),
        &["Carla"],
        1,
    );
    guest(
        app,
        line(
            2,
            "Carla",
            crate::ui::shots::sample(
                "no mic for me today, I’ll type here 🙃",
                "yo sin micro hoy, os escribo por aquí 🙃",
            ),
            1,
            false,
        ),
    );
    let what = t!("chat-keyboard-and-mouse");
    system(
        app,
        &t!("chat-name-you-gave-what", name = "Bea", what = what),
        &[what],
        2,
    );
    guest(
        app,
        line(
            1,
            "Ana",
            crate::ui::shots::sample(
                "ok, the lobby code is 7KQ2-MA",
                "vale, el código del lobby es 7KQ2-MA",
            ),
            3,
            true,
        ),
    );
    guest(
        app,
        line(
            0,
            "Bea",
            crate::ui::shots::sample(
                "Ready, come in. Build guide: coroom.example.com/guide",
                "Listo, entrad. Guía de la build: coroom.example.com/guia",
            ),
            3,
            false,
        ),
    );
    app.chat.unread = 0;
    app.chat.bubbles.clear();
}
