use super::*;

#[test]
fn leaving_the_video_gives_the_mouse_and_keyboard_back() {
    let mut app = watching();
    app.update(Message::Guest(Msg::ToggleImmersive));
    app.chat.composing = true;
    let effects = app.update(Message::Navigate(Page::Home));
    assert!(
        effects.contains(&Effect::SetImmersive(false)),
        "{effects:?}"
    );
    assert!(effects.contains(&Effect::FocusChat(false)), "{effects:?}");
    assert!(!app.chat.composing);
}

#[test]
fn the_pointer_only_matters_to_the_interface_over_its_pieces() {
    use iced_core::{Point, Size};
    let mut app = app();
    shots::video(&mut app);
    let size = Size::new(1280.0, 800.0);
    let state = app.guest.as_ref().expect("invitado");
    assert!(state.bar_visible(app.now));
    assert!(pointer_over_ui(&app, Point::new(600.0, 20.0), size));
    assert!(pointer_over_ui(&app, Point::new(40.0, 790.0), size));
    assert!(!pointer_over_ui(&app, Point::new(600.0, 400.0), size));
    app.update(Message::Guest(Msg::TogglePanel(Tab::Connection)));
    assert!(pointer_over_ui(&app, Point::new(1200.0, 400.0), size));
    assert!(!pointer_over_ui(&app, Point::new(600.0, 400.0), size));
    app.update(Message::Guest(Msg::ClosePanel));
    app.fullscreen = true;
    let now = app.now;
    let state = app.guest.as_mut().expect("invitado");
    state.bar_until = now - Duration::from_millis(1);
    assert!(!state.bar_visible(now));
    assert!(!state.pill_visible(now, true));
    state.level_changed_at = Some(now);
    assert!(state.pill_visible(now, true));
    assert_eq!(state.next_tick(), Some(now + PILL_FLASH));
    assert!(!state.pill_visible(now + PILL_FLASH, true));
}

#[test]
fn nothing_animates_with_the_input_taken() {
    let mut app = watching();
    let state = app.guest.as_mut().expect("invitado");
    let now = state.now;
    place_panel(state, Some(Tab::People), now, false);
    assert!(
        state.animating(Motion::FULL),
        "suelto, el panel entra animado"
    );
    assert_eq!(
        state.panel_drawn(now, Motion::FULL),
        Some((Tab::People, 1.0)),
        "empieza fuera, a la derecha"
    );
    app.update(Message::Guest(Msg::ForwardingChanged(true)));
    let state = app.guest.as_ref().expect("invitado");
    assert!(!state.animating(Motion::FULL), "tomados, nada se anima");
    let motion = state.motion(Motion::FULL);
    assert_eq!(state.panel_drawn(app.now, motion), Some((Tab::People, 0.0)));
    assert_eq!(state.bar_hidden(app.now, motion), Some(0.0));
    assert_eq!(state.cover(app.now, motion), None, "ni el fundido");
    let mut app = app;
    app.update(Message::Guest(Msg::ClosePanel));
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(state.panel_drawn(app.now, state.motion(Motion::FULL)), None);
}

#[test]
fn turning_the_video_off_pauses_the_input_and_keeps_the_bar() {
    let mut app = app();
    shots::video(&mut app);
    let effects = app.update(Message::Guest(Msg::ToggleVideo));
    assert_eq!(effects, [Effect::SetVideoPaused(true)]);
    let state = app.guest.as_ref().expect("invitado");
    assert!(state.video_off && state.video_off_shown() && state.voice_only());
    assert_eq!(bar_facts(state), "Voice only");
    assert_eq!(
        input_hint(&app, state),
        None,
        "no hay imagen en la que hacer clic"
    );
    assert!(pad_paused(&app), "el mando, en reposo y sin desconectarse");
    assert!(!app.wants_idle_inhibit(), "sin imagen no hay qué mirar");
    app.now += motion::BAR_HIDE + Duration::from_secs(5);
    app.update(Message::Tick);
    assert!(app.guest.as_ref().is_some_and(|g| g.bar_visible(app.now)));
    app.update(Message::FullscreenChanged(true));
    assert!(
        app.keeps_refresh(),
        "a pantalla completa, como una sala de voz"
    );
    assert!(!app.hides_pointer());
    assert!(
        app.guest
            .as_ref()
            .is_some_and(|g| g.pill_visible(app.now, true)),
        "la latencia a la vista"
    );
    assert!(app.update(Message::Guest(Msg::ToggleImmersive)).is_empty());
    assert!(app.guest.as_ref().is_some_and(|g| !g.immersive));
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(false))));
    assert!(app.guest.as_ref().is_some_and(|g| !g.video_off_shown()));
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(true))));
    assert!(app.guest.as_ref().is_some_and(State::video_off_shown));
    app.update(Message::FullscreenChanged(false));
    let effects = app.update(Message::Guest(Msg::ToggleVideo));
    assert_eq!(effects, [Effect::SetVideoPaused(false)]);
    let state = app.guest.as_ref().expect("invitado");
    assert!(!state.video_off && !state.voice_only());
    assert!(
        state.cover(app.now, Motion::FULL).is_some(),
        "la imagen entra con su fundido"
    );
    assert!(!pad_paused(&app));
    assert!(app.wants_idle_inhibit());
    app.update(Message::Guest(Msg::ToggleImmersive));
    let effects = app.update(Message::Guest(Msg::ToggleVideo));
    assert_eq!(
        effects,
        [Effect::SetImmersive(false), Effect::SetVideoPaused(true)]
    );
    assert!(
        app.guest
            .as_ref()
            .is_some_and(|g| !g.immersive && g.video_off)
    );
    app.update(Message::Event(Event::GuestEnded(None)));
    start(&mut app, "M3XK8P".into());
    assert!(app.guest.as_ref().is_some_and(|g| !g.video_off));
}
