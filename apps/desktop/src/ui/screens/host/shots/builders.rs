use super::*;

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("08-share", host_setup),
    ("08-share-window", host_setup_window),
    ("08-share-advanced", host_setup_advanced),
    ("08-share-wayland", host_setup_wayland),
    ("08-share-voice-only", |app| {
        host_setup(app);
        app.update(Message::Host(Msg::Mode(ShareMode::Nothing)));
    }),
    ("09-room-open", host_room),
    ("09-room-creating", |app| {
        host_setup(app);
        let preview = VideoFeed::detached();
        preview.push(game_frame(1, 640, 360), None, None);
        app.update(Message::Host(Msg::Start));
        app.update(Message::Event(Event::HostStarted(Ok(preview))));
        settle(app);
        app.toasts.clear();
    }),
    ("09-room-not-sharing", |app| {
        host_room(app);
        app.update(Message::Host(Msg::StopSharing));
        app.update(Message::Event(Event::SourceSwitched(Ok(()))));
        settle(app);
        app.toasts.clear();
    }),
    ("09-room-voice-only", |app| {
        host_room(app);
        let guests = app.host.room.as_ref().map(|room| {
            let guests = room.guests.iter().map(|status| GuestStatus {
                video_paused: status.guest == GuestId(2),
                ..status.clone()
            });
            (guests.collect(), room.voice.clone())
        });
        if let Some((guests, voice)) = guests {
            app.update(Message::Event(Event::HostGuests(guests, voice)));
        }
        settle(app);
        app.toasts.clear();
    }),
    ("09-room-person-open", |app| {
        host_room(app);
        expanded(app, Person::Guest(GuestId(2)));
    }),
    ("09-room-pad-not-created", |app| {
        host_room(app);
        let guests = app.host.room.as_ref().map(|room| {
            let guests = room.guests.iter().map(|status| GuestStatus {
                gamepad_problem: (status.guest == GuestId(2)).then(|| {
                    "no se puede abrir /dev/uinput para crear el mando virtual. Instala la \
                     regla udev de coroom y vuelve a entrar en la sesión:\n  echo \
                     'KERNEL==\"uinput\", SUBSYSTEM==\"misc\", TAG+=\"uaccess\"' | sudo \
                     tee /etc/udev/rules.d/60-coroom-uinput.rules"
                        .to_owned()
                }),
                ..status.clone()
            });
            (guests.collect(), room.voice.clone())
        });
        if let Some((guests, voice)) = guests {
            app.update(Message::Event(Event::HostGuests(guests, voice)));
        }
        settle(app);
        app.toasts.clear();
        expanded(app, Person::Guest(GuestId(2)));
    }),
    ("09-room-own-row-open", |app| {
        host_room(app);
        expanded(app, Person::Me);
    }),
    ("09-room-wide", |app| {
        host_room_join_request(app);
        window(app, WIDE);
        expanded(app, Person::Guest(GuestId(1)));
    }),
    ("09-room-narrow", |app| {
        host_room_join_request(app);
        window(app, NARROW);
        expanded(app, Person::Guest(GuestId(2)));
    }),
    ("09-room-narrow-people", |app| {
        host_room(app);
        window(app, NARROW);
    }),
    ("09-room-switch-source", host_room_switch),
    ("09-room-join-request", host_room_join_request),
    ("09-room-join-request-switch", |app| {
        host_room_switch(app);
        join_request(app);
    }),
    ("09-room-handing-over", |app| {
        host_room(app);
        let first = app.host.room.as_ref().and_then(|room| room.guests.first());
        if let Some((guest, name)) = first.map(|status| (status.guest, status.name.clone())) {
            offer_handoff(app, guest, name);
        }
        settle(app);
    }),
    ("09-room-encoder-stopped", |app| {
        alerted(app, &[HostAlert::EncoderStopped])
    }),
    ("09-room-encoder-failed", |app| {
        alerted(app, &[HostAlert::EncoderStopped, HostAlert::EncoderFailed]);
    }),
    ("09-room-server-lost", |app| {
        alerted(app, &[HostAlert::ServerLost])
    }),
    ("09-room-server-unreachable", |app| {
        alerted(app, &[HostAlert::ServerLost, HostAlert::ServerUnreachable]);
    }),
    ("10-stop-sharing", host_stop_dialog),
];

fn alerted(app: &mut App, alerts: &[HostAlert]) {
    host_room(app);
    for alert in alerts {
        super::super::raise(app, *alert);
    }
}
