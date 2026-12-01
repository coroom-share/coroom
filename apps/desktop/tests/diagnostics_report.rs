use std::time::Instant;

use coroom_desktop::ui::app::{App, Effect, Event, Message, Shortcut};
use coroom_desktop::ui::screens::diagnostics::{Msg, scrub, scrub_addresses};
use coroom_desktop::ui::settings::Settings;
use coroom_desktop::ui::system::SystemAppearance;
use coroom_ui::font::Fonts;

fn app() -> App {
    App::new(
        Settings::default(),
        SystemAppearance::default(),
        Fonts::default(),
        Instant::now(),
    )
}

#[test]
fn open_asks_for_the_doctor_once_and_close_closes() {
    let mut app = app();
    assert_eq!(
        app.update(Message::Diagnostics(Msg::Open)),
        [Effect::RunDoctor]
    );
    assert!(app.diagnostics.open);
    app.update(Message::Diagnostics(Msg::Close));
    assert!(!app.diagnostics.open);
    assert!(
        app.update(Message::Diagnostics(Msg::Open)).is_empty(),
        "already asked"
    );
    app.update(Message::Event(Event::Doctor(vec!["coroom 1.0.0".into()])));
    assert!(!app.diagnostics.doctor_pending);
    app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.diagnostics.open, "Esc closes it");
    assert!(app.update(Message::Diagnostics(Msg::Open)).is_empty());
}

#[test]
fn addresses_and_names_are_scrubbed() {
    assert_eq!(
        scrub_addresses("from 198.51.100.7:4433, 192.168.1.1 and [2001:db8::1]:9."),
        "from [public IPv4], [local network] and [global IPv6]."
    );
    assert_eq!(scrub_addresses("100.64.0.9"), "[ISP IPv4]");
    let plain = "coroom 1.0.0 · AV1 1920×1080 · coroom_session::remote · 12:30 · cafe:beef";
    assert_eq!(scrub_addresses(plain), plain);
    let names = vec![("Ana".to_owned(), "guest".to_owned())];
    assert_eq!(
        scrub("ana and Ana, but not Anabel nor banana", &names),
        "guest and guest, but not Anabel nor banana"
    );
    assert_eq!(
        scrub("in /home/example/.local/share/coroom", &[]),
        "in [path]"
    );
}
