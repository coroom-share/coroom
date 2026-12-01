use super::*;

#[test]
fn the_tick_refreshes_when_never_refreshed_without_busy_looping() {
    let mut app = app();
    app.screen = crate::ui::app::Screen::Main;
    app.page = Page::Host;
    assert!(app.host.refreshed_at.is_none());
    assert_eq!(app.next_tick(), Some(app.now), "toca ya");
    assert_eq!(
        app.update(Message::Tick),
        [Effect::LoadShareOptions(SourceChoice::Screen)]
    );
    assert_eq!(app.next_tick(), None, "mirando: nada que esperar");
    assert!(app.update(Message::Tick).is_empty(), "una sola petición");
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: Vec::new(),
        targets_error: None,
        apps: Ok(Vec::new()),
    })));
    let next = app.next_tick().expect("siguiente vistazo");
    assert_eq!(next, app.now + REFRESH);
    assert!(app.update(Message::Tick).is_empty(), "aún no toca");
    app.now = next;
    assert_eq!(
        app.update(Message::Tick),
        [Effect::LoadShareOptions(SourceChoice::Screen)]
    );
    app.host.refreshing = false;
    app.screen = crate::ui::app::Screen::Login;
    assert!(app.update(Message::Tick).is_empty());
    assert_eq!(app.next_tick(), None);
}

#[test]
fn options_for_another_source_are_still_searching() {
    let mut app = app();
    app.screen = crate::ui::app::Screen::Main;
    app.update(Message::Navigate(Page::Host));
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: vec![CaptureTarget::Monitor {
            id: 1,
            name: "Monitor".into(),
        }],
        targets_error: None,
        apps: Ok(Vec::new()),
    })));
    app.update(Message::Host(Msg::Mode(ShareMode::Window)));
    assert!(
        app.host.current_options().is_none(),
        "las de la pantalla no valen"
    );
    assert!(!app.host.system_picks());
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: Vec::new(),
        targets_error: None,
        apps: Ok(Vec::new()),
    })));
    assert!(app.host.current_options().is_none());
    assert_eq!(
        app.update(Message::Tick),
        [Effect::LoadShareOptions(SourceChoice::App)]
    );
}

#[test]
fn a_failed_enumeration_is_explained_once() {
    let mut app = app();
    app.screen = crate::ui::app::Screen::Main;
    app.update(Message::Navigate(Page::Host));
    let failed = || {
        Message::Event(Event::ShareOptions(ShareOptions {
            source: SourceChoice::Screen,
            targets: Vec::new(),
            targets_error: Some("sin acceso a la pantalla".into()),
            apps: Ok(Vec::new()),
        }))
    };
    app.update(failed());
    app.update(failed());
    let warnings = app
        .toasts
        .iter()
        .filter(|t| t.text == t!("host-could-not-list-monitors"))
        .count();
    assert_eq!(warnings, 1, "{:?}", app.toasts);
    assert!(!app.host.system_picks());
}

#[test]
fn the_lobby_stops_once_the_room_is_open() {
    let mut app = app();
    let effects = app.update(Message::Host(Msg::Start));
    assert!(!effects.contains(&Effect::StopLobby), "{effects:?}");
    let started = app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    assert_eq!(started[0], Effect::StopLobby, "{started:?}");
    assert!(
        started.contains(&Effect::PreviewVisible(app.preview_visible())),
        "{started:?}"
    );
}

#[test]
fn pad_slots_offer_the_preferred_first() {
    let names: Vec<String> = pad_choices(3, 4).iter().map(ToString::to_string).collect();
    assert_eq!(
        names,
        [
            "No controller",
            "Player 3",
            "Player 1",
            "Player 2",
            "Player 4"
        ]
    );
    assert_eq!(pad_choices(0, 2).len(), 3);
    assert_eq!(spaced("K7Q2MZ"), "K7Q 2MZ");
}
