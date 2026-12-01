use std::time::Instant;

use coroom_session::remote::{ChatAuthor, ChatLine, SessionEvent};

use super::Entry;
use crate::ui::app::{App, Event, Message};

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
    }
}

pub(crate) fn system(app: &mut App, spans: &[(&str, bool)], minutes: u64) {
    let at_unix_ms = BASE_MS + minutes * 60_000;
    let clock = crate::localtime::hhmm((at_unix_ms / 1000) as i64, 0);
    app.chat.push(Entry::System {
        seq: 0,
        spans: spans
            .iter()
            .map(|(text, bold)| ((*text).to_owned(), *bold))
            .collect(),
        at_unix_ms,
        clock,
    });
}

pub(crate) fn conversation(app: &mut App) {
    app.chat.set_utc_offset(0, Instant::now());
    app.chat.entries.clear();
    system(app, &[("Entraste a la sala", false)], 0);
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
            "Buenas, arranco en 2 min, estoy actualizando el juego",
            0,
            false,
        ),
    );
    system(app, &[("Carla", true), (" entró a la sala", false)], 1);
    guest(
        app,
        line(
            2,
            "Carla",
            "yo sin micro hoy, os escribo por aquí 🙃",
            1,
            false,
        ),
    );
    system(app, &[("Bea te dio ", false), ("teclado y ratón", true)], 2);
    guest(
        app,
        line(1, "Ana", "vale, el código del lobby es 7KQ2-MA", 3, true),
    );
    guest(
        app,
        line(
            0,
            "Bea",
            "Listo, entrad. Guía de la build: coroom.example.com/guia",
            3,
            false,
        ),
    );
    app.chat.unread = 0;
    app.chat.bubbles.clear();
}
