use super::*;

pub(crate) fn host_room(app: &mut App) {
    host_setup(app);
    let preview = VideoFeed::detached();
    preview.push(game_frame(1, 640, 360), None, None);
    app.update(Message::Host(Msg::Start));
    app.update(Message::Event(Event::HostStarted(Ok(preview))));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "K7Q2MZ".to_owned(),
        fingerprint: "a1".repeat(32),
    })));
    app.update(Message::Event(Event::Host(SessionEvent::VideoCodec {
        codec: coroom_session::codec::Codec::Av1,
        detail: "encodes SVT-AV1".to_owned(),
    })));
    app.update(Message::Event(Event::HostGuests(
        vec![
            guest_status(
                1,
                "Bea",
                Permissions {
                    keyboard_mouse: true,
                    gamepad_slot: None,
                    voice: true,
                    gamepad_raw: true,
                },
                14.2,
            ),
            with_pad(
                guest_status(
                    2,
                    "Carla",
                    Permissions {
                        keyboard_mouse: false,
                        gamepad_slot: Some(1),
                        voice: false,
                        gamepad_raw: true,
                    },
                    61.4,
                ),
                GuestPad {
                    name: crate::ui::shots::sample(
                        "Sample wireless controller",
                        "Mando inalámbrico de ejemplo",
                    )
                    .to_owned(),
                    vendor: 0x1234,
                    product: 0x5678,
                    transport: PadTransport::Hid,
                    raw: true,
                    note: None,
                },
            ),
        ],
        HostVoice {
            enabled: true,
            mic_muted: false,
            talkers: vec![1],
        },
    )));
    app.update(Message::Host(Msg::Volume(GuestId(2), 60)));
    app.update(Message::Host(Msg::Hear(GuestId(2), false)));
    app.host.motion.live_since = app.now.checked_sub(Duration::from_secs(12 * 60 + 4));
    settle(app);
    app.toasts.clear();
}

pub(super) fn expanded(app: &mut App, person: Person) {
    app.update(Message::Host(Msg::Expand(person)));
    settle(app);
}

pub(super) fn window(app: &mut App, (width, height): (u32, u32)) {
    app.window = iced_core::Size::new(width as f32, height as f32);
}

pub(crate) fn host_room_switch(app: &mut App) {
    host_room(app);
    app.update(Message::Host(Msg::ChangeSource(true)));
    app.update(Message::Host(Msg::Mode(ShareMode::Window)));
    let game = coroom_session::capture::CaptureTarget::Window {
        id: 7,
        title: crate::ui::shots::sample(
            "Sample fighting game — Definitive special edition (DirectX 12)",
            "Juego de lucha de ejemplo — Edición especial definitiva (DirectX 12)",
        )
        .to_owned(),
        app: Some("juego.exe".to_owned()),
    };
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::App,
        targets: vec![game.clone()],
        targets_error: None,
        apps: Ok(playing(&[
            ("juego.exe", crate::ui::shots::sample("Game", "Juego")),
            ("orbit.exe", "Orbit Browser"),
            ("wavelet.exe", "Wavelet Voice"),
        ])),
    })));
    app.update(Message::Host(Msg::Target(TargetOption(game))));
    settle(app);
    app.toasts.clear();
}

pub(crate) fn host_stop_dialog(app: &mut App) {
    host_room(app);
    app.dialog = Some(Dialog::StopSharing);
}

pub(crate) fn host_room_join_request(app: &mut App) {
    host_room(app);
    join_request(app);
}

pub(crate) fn join_request(app: &mut App) {
    app.update(Message::Event(Event::Presence {
        user: 4,
        online: true,
    }));
    app.update(Message::Event(Event::JoinRequested {
        from_user: 4,
        from_name: "Dani".to_owned(),
    }));
    if let Some(request) = app.host.join_requests.first_mut() {
        request.at = app
            .now
            .checked_sub(std::time::Duration::from_secs(6))
            .unwrap_or(app.now);
    }
    app.toasts.clear();
}

pub(crate) fn scroll_of(name: &str) -> f32 {
    match name {
        "09-room-narrow-people" => 420.0,
        "09-room-pad-not-created" => 360.0,
        _ => 0.0,
    }
}
