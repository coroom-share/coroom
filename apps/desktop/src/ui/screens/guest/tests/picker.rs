use super::*;

#[test]
fn the_pad_picker_chooses_by_click_or_by_pressing_a_button() {
    use coroom_session::input::gamepad::{PadKind, PadLooks};
    let mut app = watching();
    let one = shots::sample_pad(0x1234, 0x5678, "Mando de ejemplo", PadKind::Hid, false);
    let two = shots::sample_pad(0x1234, 0x9abc, "Mando de ejemplo 2", PadKind::XInput, false);
    let both = vec![one.clone(), two.clone()];
    let pressed = |count: u64, key: Option<&PadKey>| PadLink {
        pressed: (count, key.cloned()),
        ..PadLink::default()
    };
    let visible = |app: &App| picker_visible(app, app.guest.as_ref().expect("invitado"));
    app.update(Message::Guest(Msg::Pads(
        both.clone(),
        pressed(3, Some(&two.key)),
    )));
    assert!(!visible(&app), "sin ranura, nada que elegir");
    let mut stats = shots::sample_stats();
    stats.allowed.gamepad_slot = Some(2);
    app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    assert!(visible(&app));
    assert_eq!(app.settings.input.pad, PadChoice::Auto);
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(
        pad_status(&app, state, app.now).and_then(|status| status.problem),
        Some(PadProblem::Choose)
    );
    assert_eq!(
        picker_choice(&app, state),
        Some(one.key.clone()),
        "el primero"
    );
    app.update(Message::Guest(Msg::PickPad(two.key.clone())));
    let effects = app.update(Message::Guest(Msg::SendPickedPad));
    assert_eq!(app.settings.input.pad, PadChoice::Pad(two.key.clone()));
    assert!(effects.contains(&Effect::SetPadChoice(PadChoice::Pad(two.key.clone()))));
    let mut sending = both.clone();
    sending[1].active = true;
    app.update(Message::Guest(Msg::Pads(
        sending.clone(),
        pressed(3, Some(&two.key)),
    )));
    assert!(!visible(&app));
    app.update(Message::Guest(Msg::OpenPadPicker));
    assert!(visible(&app));
    app.update(Message::Guest(Msg::Pads(
        sending.clone(),
        pressed(4, Some(&one.key)),
    )));
    assert_eq!(app.settings.input.pad, PadChoice::Pad(one.key.clone()));
    assert!(!visible(&app));
    app.update(Message::Guest(Msg::Pads(
        both.clone(),
        pressed(4, Some(&one.key)),
    )));
    app.settings.input.pad = PadChoice::Auto;
    app.update(Message::Guest(Msg::OpenPadPicker));
    app.update(Message::Guest(Msg::ClosePadPicker));
    assert!(!visible(&app));
    app.update(Message::Guest(Msg::Pads(
        both.clone(),
        pressed(5, Some(&one.key)),
    )));
    assert_eq!(
        app.settings.input.pad,
        PadChoice::Auto,
        "cerrado, pulsar no elige"
    );
    let keyboard = ConnectedPad {
        looks: PadLooks::NotAPad,
        ..shots::sample_pad(0x1234, 0x0001, "Teclado de ejemplo", PadKind::Hid, false)
    };
    app.update(Message::Guest(Msg::OpenPadPicker));
    app.update(Message::Guest(Msg::Pads(
        vec![keyboard.clone()],
        pressed(5, None),
    )));
    assert!(visible(&app));
    app.update(Message::Guest(Msg::PickPad(keyboard.key.clone())));
    app.update(Message::Guest(Msg::SendPickedPad));
    assert_eq!(app.settings.input.pad, PadChoice::Pad(keyboard.key));
}

#[test]
fn the_input_hint_follows_the_permission_and_the_capture() {
    let mut app = watching();
    let hint = |app: &App| input_hint(app, app.guest.as_ref().expect("invitado"));
    assert_eq!(
        hint(&app).as_deref(),
        Some("Click the picture to use the keyboard and mouse"),
        "con el permiso recién dado, aún no se reenvía"
    );
    app.update(Message::Guest(Msg::ForwardingChanged(true)));
    assert_eq!(
        hint(&app).as_deref(),
        Some("Ctrl+Alt+R releases the keyboard and mouse")
    );
    app.settings.input.shortcuts.release = 'T';
    assert!(hint(&app).is_some_and(|text| text.starts_with("Ctrl+Alt+T ")));
    let mut stats = shots::sample_stats();
    stats.allowed.keyboard_mouse = false;
    stats.allowed.gamepad_slot = Some(1);
    app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    assert_eq!(hint(&app), None);
    let mut app = watching();
    app.now += motion::BAR_HIDE + Duration::from_millis(1);
    let state = app.guest.as_ref().expect("invitado");
    assert!(input_hint(&app, state).is_some());
    assert!(!state.pill_visible(app.now, true));
    assert!(state.pill_visible(app.now, false));
    app.update(Message::Event(Event::Guest(SessionEvent::Sharing(false))));
    assert_eq!(hint(&app), None);
}
