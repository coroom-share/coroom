use super::*;

#[test]
fn panel_tabs() {
    let mut app = watching();
    assert!(app.update(Message::Guest(Msg::ToggleStats)).is_empty());
    assert_eq!(
        app.guest.as_ref().and_then(|g| g.panel),
        Some(Tab::Connection)
    );
    assert!(!app.chat.open);
    app.update(Message::Event(Event::Guest(SessionEvent::EpochChanged {
        epoch: 1,
    })));
    assert_eq!(
        app.update(Message::Guest(Msg::ShowTab(Tab::Chat))),
        [Effect::FocusChat(true)]
    );
    assert!(app.chat.open && app.chat.composing);
    assert_eq!(
        app.update(Message::Guest(Msg::TogglePeople)),
        [Effect::FocusChat(false)]
    );
    assert_eq!(app.guest.as_ref().and_then(|g| g.panel), Some(Tab::People));
    assert!(!app.chat.open && !app.chat.composing);
    app.update(Message::Guest(Msg::TogglePeople));
    assert_eq!(app.guest.as_ref().and_then(|g| g.panel), None);
    app.update(Message::Guest(Msg::TogglePanel(Tab::Connection)));
    app.now += motion::BAR_HIDE * 2;
    assert!(app.guest.as_ref().is_some_and(|g| g.bar_visible(app.now)));
    app.update(Message::Guest(Msg::ClosePanel));
    assert_eq!(app.guest.as_ref().and_then(|g| g.panel), None);
    assert_eq!(Tab::ALL, [Tab::Chat, Tab::People, Tab::Connection]);
}

#[test]
fn panel_shortcuts_from_another_page_return_to_the_room() {
    let mut app = watching();
    app.update(Message::Guest(Msg::TogglePanel(Tab::Chat)));
    app.update(Message::Navigate(Page::Home));
    assert!(
        !chat::visible(&app),
        "desde otra página el chat no está a la vista"
    );
    app.update(Message::Event(Event::Guest(SessionEvent::ChatMessage(
        chat::shots::line(0, "Bea", "hola", 1, false),
    ))));
    assert_eq!(app.chat.unread, 1);
    app.update(Message::Navigate(Page::Host));
    assert_eq!(
        app.chat.unread, 0,
        "con el chat abierto, al volver se da por leído"
    );
    app.update(Message::Navigate(Page::Settings));
    app.update(Message::Guest(Msg::ToggleStats));
    assert_eq!(app.screen, Screen::Guest);
    assert_eq!(
        app.guest.as_ref().and_then(|g| g.panel),
        Some(Tab::Connection)
    );
}

#[test]
fn the_rail_leaves_the_video_without_leaving_the_room() {
    let mut app = app();
    shots::video(&mut app);
    assert_eq!((app.screen, app.page), (Screen::Guest, Page::Host));
    assert!(app.video_in_front() && !app.away_from_room());
    assert!(!pad_paused(&app), "en la sala, el mando va");
    let feed = Arc::clone(&app.guest.as_ref().expect("invitado").feed);
    for page in [Page::Home, Page::Friends, Page::Settings, Page::Account] {
        let effects = app.update(Message::Navigate(page));
        assert!(
            !effects
                .iter()
                .any(|e| matches!(e, Effect::Leave | Effect::SetImmersive(true))),
            "{page:?}: no sale de la sala ({effects:?})"
        );
        assert_eq!((app.screen, app.page), (Screen::Main, page));
        assert!(app.in_room_as_guest() && app.away_from_room(), "{page:?}");
        assert!(!app.video_in_front(), "{page:?}: el vídeo no está delante");
        assert!(
            pad_paused(&app),
            "{page:?}: el mando, en reposo y sin desconectarse"
        );
    }
    set_added(&mut app, 48, 0.1, 22.0);
    assert_eq!(app.guest.as_ref().and_then(State::rtt_ms), Some(22.0));
    feed.push(frame(), None, None);
    assert!(feed.has_frame(), "el vídeo sigue llegando");
    app.update(Message::Event(Event::Guest(SessionEvent::ChatMessage(
        chat::shots::line(0, "Bea", "¿seguís ahí?", 1, false),
    ))));
    assert_eq!(
        app.chat.unread, 1,
        "el chat sigue, sin leer desde otra página"
    );
    app.update(Message::Navigate(Page::Host));
    assert_eq!((app.screen, app.page), (Screen::Guest, Page::Host));
    assert!(app.video_in_front());
    assert!(!pad_paused(&app));
    assert_eq!(
        app.guest.as_ref().map(|g| g.phase),
        Some(Phase::Video),
        "al volver, la imagen sin esperar"
    );
    app.update(Message::Shortcut(crate::ui::app::Shortcut::Go(
        Page::Friends,
    )));
    assert_eq!((app.screen, app.page), (Screen::Main, Page::Friends));
    app.update(Message::Shortcut(crate::ui::app::Shortcut::Back));
    assert_eq!(
        (app.screen, app.page),
        (Screen::Guest, Page::Host),
        "atrás vuelve a la sala"
    );
    assert!(app.guest.is_some());
}

#[test]
fn the_rail_sits_left_of_the_video_in_a_window() {
    let mut app = app();
    shots::video(&mut app);
    app.window = iced_core::Size::new(1180.0, 780.0);
    assert!(rail_shown(&app));
    assert_eq!(video_left(&app), ui::RAIL_NARROW + 1.0);
    let size = app.window;
    assert!(pointer_over_ui(
        &app,
        iced_core::Point::new(10.0, 400.0),
        size
    ));
    app.window = iced_core::Size::new(1400.0, 780.0);
    assert_eq!(video_left(&app), ui::RAIL_WIDE + 1.0);
    app.update(Message::FullscreenChanged(true));
    assert!(!rail_shown(&app));
    assert_eq!(video_left(&app), 0.0);
}

#[test]
fn the_sound_menu_keeps_the_bar_and_escape_closes_it() {
    let mut app = watching();
    app.update(Message::Guest(Msg::ToggleSoundMenu));
    app.now += motion::BAR_HIDE * 2;
    let state = app.guest.as_ref().expect("invitado");
    assert!(state.sound_menu && state.bar_visible(app.now));
    app.update(Message::Shortcut(crate::ui::app::Shortcut::Escape));
    assert!(!app.guest.as_ref().expect("invitado").sound_menu);
    assert!(app.dialog.is_none(), "el primer Esc no pregunta si salir");
    app.update(Message::Guest(Msg::GameVolume(70)));
    app.update(Message::Guest(Msg::GameVolumeDone));
    assert_eq!(app.settings.audio.game_volume, 70);
}

#[test]
fn colors_are_from_the_palette() {
    let app = app();
    let dark = dark(&app);
    assert_ne!(dark.accent_text.color(), iced_core::Color::TRANSPARENT);
}
