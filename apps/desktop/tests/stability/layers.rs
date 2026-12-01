use super::probe::*;
use super::*;

pub(super) type Toggle = (&'static str, fn(&mut App), fn(&mut App));

pub(super) const TOGGLES: [Toggle; 7] = [
    (
        "quién habla",
        |app| {
            if state(app).members.is_empty() {
                state(app).members = ["Bea", "Ana", "Carla"]
                    .into_iter()
                    .zip(0..)
                    .map(|(name, guest)| RoomMember {
                        guest,
                        leaf: guest,
                        name: name.to_owned(),
                        user: 0,
                        avatar: None,
                        you: guest == 1,
                    })
                    .collect();
            }
            speaking(app, &["host", "guest 2"]);
            assert!(
                !guest::talking_names(app.guest.as_ref().expect("sala")).is_empty(),
                "la capa de quién habla se ve"
            );
        },
        |app| speaking(app, &[]),
    ),
    (
        "aviso de reconexión",
        |app| {
            let at = app.now + Duration::from_secs(3);
            state(app).reconnecting = Some(guest::Reconnecting {
                attempt: 2,
                of: 5,
                at,
                reason: "la red dejó de responder".to_owned(),
            });
        },
        |app| state(app).reconnecting = None,
    ),
    (
        "teclado y ratón",
        |app| stats(app).allowed.keyboard_mouse = true,
        |app| stats(app).allowed.keyboard_mouse = false,
    ),
    (
        "botón del micrófono",
        |app| stats(app).voice = true,
        |app| {
            let stats = stats(app);
            stats.voice = false;
            stats.mic_muted = true;
        },
    ),
    (
        "teclado y ratón tomados",
        |app| {
            app.update(Message::Guest(guest::Msg::ForwardingChanged(true)));
        },
        |app| {
            app.update(Message::Guest(guest::Msg::ForwardingChanged(false)));
        },
    ),
    (
        "menú del sonido",
        |app| {
            app.update(Message::Guest(guest::Msg::ToggleSoundMenu));
            assert!(state(app).sound_menu, "el menú se abre");
        },
        |app| {
            app.update(Message::Guest(guest::Msg::ToggleSoundMenu));
        },
    ),
    (
        "nada compartido",
        |app| {
            app.update(Message::Event(Event::Guest(SessionEvent::Sharing(false))));
        },
        |app| {
            app.update(Message::Event(Event::Guest(SessionEvent::Sharing(true))));
        },
    ),
];
