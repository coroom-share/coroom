use super::*;

pub(crate) fn sample_pad(
    vendor: u16,
    product: u16,
    name: &str,
    kind: PadKind,
    active: bool,
) -> ConnectedPad {
    ConnectedPad {
        key: PadKey {
            vendor,
            product,
            name: name.to_owned(),
        },
        looks: coroom_session::input::gamepad::PadLooks::Gamepad,
        kind,
        active,
    }
}

pub(crate) fn guest_people(app: &mut App) {
    video(app);
    if let Some(stats) = app.guest.as_mut().and_then(|state| state.stats.as_mut()) {
        stats.allowed.gamepad_slot = Some(2);
    }
    app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(0, 0, "Bea", false),
        member(1, 1, "Ana", true),
        member(2, 2, "Carla", false),
        member(3, 3, "Dani", false),
    ]))));
    app.update(Message::Guest(Msg::Hear(2, false)));
    app.update(Message::Guest(Msg::Volume(0, 150)));
    let first = sample_pad(
        0x1234,
        0x5678,
        crate::ui::shots::sample("Sample controller", "Mando de ejemplo"),
        PadKind::Hid,
        true,
    );
    let second = sample_pad(
        0x1234,
        0x9abc,
        crate::ui::shots::sample("Sample controller 2", "Mando de ejemplo 2"),
        PadKind::XInput,
        false,
    );
    app.settings.input.pad = PadChoice::Pad(first.key.clone());
    let tal_cual = PadLink {
        raw: Some(true),
        ..PadLink::default()
    };
    app.update(Message::Guest(Msg::Pads(
        vec![first.clone()],
        tal_cual.clone(),
    )));
    app.update(Message::Guest(Msg::Pads(
        vec![first, second],
        tal_cual.clone(),
    )));
    speaking(app, &["host"]);
    if let Some(stats) = app.guest.as_mut().and_then(|state| state.stats.as_mut()) {
        stats.voice = true;
    }
    app.update(Message::Guest(Msg::MicVolume(120)));
    app.update(Message::Guest(Msg::ShowTab(Tab::People)));
    app.toasts.clear();
    settled(app);
}

pub(crate) fn guest_pad_failed(app: &mut App) {
    guest_people(app);
    let pad = sample_pad(
        0x1234,
        0x5678,
        crate::ui::shots::sample("Sample controller", "Mando de ejemplo"),
        PadKind::Hid,
        true,
    );
    app.update(Message::Guest(Msg::Pads(
        vec![pad],
        PadLink {
            raw: Some(false),
            report: Some(coroom_session::remote::PadReport {
                state: coroom_session::remote::HostPadState::Failed(
                    "no se puede abrir /dev/uinput para crear el mando virtual".to_owned(),
                ),
                note: None,
            }),
            error: None,
            pressed: Default::default(),
        },
    )));
    settled(app);
}

pub(crate) fn guest_pad_picker(app: &mut App) {
    video(app);
    app.settings.input.pad = PadChoice::Auto;
    let mut keyboard = sample_pad(
        0x1234,
        0x0001,
        "Teclado de ejemplo",
        PadKind::Converted(PadNote::NoRawInterface),
        false,
    );
    keyboard.looks = coroom_session::input::gamepad::PadLooks::NotAPad;
    app.update(Message::Guest(Msg::Pads(
        vec![
            sample_pad(
                0x1234,
                0x5678,
                crate::ui::shots::sample("Sample controller", "Mando de ejemplo"),
                PadKind::Hid,
                false,
            ),
            sample_pad(
                0x1234,
                0x9abc,
                crate::ui::shots::sample("Sample controller 2", "Mando de ejemplo 2"),
                PadKind::Converted(PadNote::NoRawInterface),
                false,
            ),
            keyboard,
        ],
        PadLink::default(),
    )));
    let mut stats = sample_stats();
    stats.allowed.gamepad_slot = Some(2);
    app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    app.toasts.clear();
    settled(app);
}

pub(crate) fn guest_no_pad(app: &mut App) {
    guest_people(app);
    app.settings.input.pad = PadChoice::Auto;
    app.update(Message::Guest(Msg::Pads(Vec::new(), PadLink::default())));
    app.toasts.clear();
    settled(app);
}
