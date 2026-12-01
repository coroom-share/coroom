use super::*;

#[test]
fn notices_say_how_to_get_out_and_go_away_after_three_seconds() {
    let mut app = watching();
    let notice = |app: &App| app.guest.as_ref().and_then(|g| g.notice(app.now));
    assert_eq!(notice(&app), None);
    app.update(Message::Guest(Msg::ForwardingChanged(true)));
    assert_eq!(notice(&app), Some(Notice::Taken));
    let (title, keys) = notice_text(&app, Notice::Taken);
    assert_eq!(title, "Keyboard and mouse in the room");
    assert_eq!(keys.as_deref(), Some("Ctrl+Alt+R to release them"));
    let shown_at = app.guest.as_ref().and_then(|g| g.notice).expect("aviso").1;
    app.now += motion::BAR_HIDE;
    app.update(Message::Tick);
    assert_eq!(
        app.guest.as_ref().and_then(State::next_tick),
        Some(shown_at + NOTICE),
        "despierta para quitarlo"
    );
    app.now = shown_at + NOTICE;
    assert_eq!(notice(&app), None, "a los 3 s, fuera");
    app.settings.input.shortcuts.immersive = 'K';
    app.update(Message::Guest(Msg::ToggleImmersive));
    assert_eq!(notice(&app), Some(Notice::Immersive));
    assert_eq!(
        notice_text(&app, Notice::Immersive).1.as_deref(),
        Some("Ctrl+Alt+K returns to desktop mode · Ctrl+Alt+R releases the keyboard and mouse")
    );
    let state = app.guest.as_ref().expect("invitado");
    assert!(!state.bar_visible(app.now), "sin barra");
    assert!(!state.pill_visible(app.now, false), "ni latencia");
    app.update(Message::PointerMoved);
    assert!(
        !app.guest.as_ref().expect("invitado").bar_visible(app.now),
        "mover el ratón no la trae"
    );
    app.now += NOTICE;
    app.update(Message::Tick);
    assert_eq!(notice(&app), None, "a los 3 s no queda nada");
    app.update(Message::Guest(Msg::ToggleImmersive));
    assert_eq!(
        notice(&app),
        Some(Notice::Taken),
        "sigue con el teclado y el ratón"
    );
    app.update(Message::Guest(Msg::ForwardingChanged(false)));
    assert_eq!(notice(&app), Some(Notice::Released));
    assert_eq!(
        notice_text(&app, Notice::Released).0,
        "You released the keyboard and mouse"
    );
}

#[test]
fn the_panel_slides_and_the_picture_fades_in() {
    let mut app = watching();
    let start = app.now;
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(
        state.cover(start, Motion::FULL),
        Some(1.0),
        "tapada al empezar"
    );
    assert_eq!(
        state.cover(start + motion::SCREEN, Motion::FULL),
        None,
        "a los 260 ms, entera"
    );
    app.update(Message::Guest(Msg::TogglePanel(Tab::Connection)));
    let state = app.guest.as_ref().expect("invitado");
    let shown = |at| {
        state
            .panel_drawn(at, Motion::FULL)
            .map(|(_, hidden)| hidden)
    };
    assert_eq!(shown(start), Some(1.0));
    assert!(shown(start + motion::PANEL / 2).is_some_and(|h| h > 0.0 && h < 1.0));
    assert_eq!(shown(start + motion::PANEL), Some(0.0));
    app.update(Message::Guest(Msg::ClosePanel));
    let state = app.guest.as_ref().expect("invitado");
    assert!(state.panel_drawn(start, Motion::FULL).is_some(), "sale");
    assert_eq!(
        state.panel_drawn(start + motion::PANEL, Motion::FULL),
        None,
        "y se va"
    );
}

#[test]
fn your_row_says_what_the_host_lets_you_do() {
    let mut app = watching();
    let set = |app: &mut App, keyboard_mouse: bool, slot: Option<u8>, voice: bool| {
        let stats = app
            .guest
            .as_mut()
            .and_then(|state| state.stats.as_mut())
            .expect("estadísticas");
        stats.allowed.keyboard_mouse = keyboard_mouse;
        stats.allowed.gamepad_slot = slot;
        stats.voice = voice;
        stats.mic_muted = false;
        own_permissions(app.guest.as_ref().expect("invitado"))
    };
    assert_eq!(
        set(&mut app, true, Some(2), true).as_deref(),
        Some("You can use: keyboard and mouse, controller as player 2, voice")
    );
    assert_eq!(
        set(&mut app, true, None, false).as_deref(),
        Some("You can use: keyboard and mouse")
    );
    assert_eq!(
        set(&mut app, false, None, true).as_deref(),
        Some("You can use: voice")
    );
    assert_eq!(
        set(&mut app, false, None, false).as_deref(),
        Some("You can only watch and listen")
    );
    app.guest.as_mut().expect("invitado").stats = None;
    assert_eq!(own_permissions(app.guest.as_ref().expect("invitado")), None);
}

#[test]
fn the_bar_says_voice_only_when_nothing_is_shared() {
    let mut app = watching();
    let state = app.guest.as_ref().expect("invitado");
    assert_ne!(bar_facts(state), "Voice only");
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(false))));
    let state = app.guest.as_ref().expect("invitado");
    assert!(state.nothing_shared() && state.voice_only());
    assert_eq!(bar_facts(state), "Voice only");
}
