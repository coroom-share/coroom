#[path = "common/host.rs"]
mod support;

use support::*;

#[test]
fn each_guest_has_a_volume_that_is_remembered_by_name() {
    let mut app = app();
    app.settings.audio.set_voice_volume("Carla", 60);
    open_room(&mut app);
    let room = app.host.room.as_ref().expect("sala");
    assert_eq!(room.volume(GuestId(1)), 100, "Bea, sin tocar");
    assert_eq!(room.volume(GuestId(2)), 60, "Carla, el recordado al llegar");
    app.settings.audio.set_voice_volume("Dani", 130);
    let effects = app.update(Message::Event(Event::HostGuests(
        vec![status(1, "Bea"), status(2, "Carla"), status(3, "Dani")],
        HostVoice::default(),
    )));
    assert_eq!(
        effects,
        [Effect::SetVoiceGain {
            host: true,
            source: 3,
            gain: 1.3,
        }],
        "solo el nuevo; Carla ya tenía el suyo"
    );
    let effects = app.update(Message::Host(Msg::Volume(GuestId(1), 150)));
    assert_eq!(
        effects,
        [Effect::SetVoiceGain {
            host: true,
            source: 1,
            gain: 1.5,
        }]
    );
    assert_eq!(
        app.host.room.as_ref().expect("sala").volume(GuestId(1)),
        150
    );
    assert_eq!(
        app.settings.audio.voice_volume("Bea"),
        100,
        "aún no se soltó"
    );
    assert!(
        app.update(Message::Host(Msg::VolumeDone(GuestId(1))))
            .is_empty()
    );
    assert_eq!(app.settings.audio.voice_volume("Bea"), 150);
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    app.update(Message::Host(Msg::Volume(GuestId(1), 100)));
    app.update(Message::Host(Msg::VolumeDone(GuestId(1))));
    assert!(!app.settings.audio.voice_volumes.contains_key("Bea"));
    app.update(Message::Event(Event::Host(SessionEvent::GuestLeft {
        guest: GuestId(2),
        kicked: false,
    })));
    let room = app.host.room.as_ref().expect("sala");
    assert!(!room.volumes.contains_key(&GuestId(2)));
    assert_eq!(room.volume(GuestId(3)), 130);
    app.update(Message::Host(Msg::Volume(GuestId(3), 255)));
    assert_eq!(
        app.host.room.as_ref().expect("sala").volume(GuestId(3)),
        MAX_VOICE_VOLUME
    );
}

#[test]
fn local_mutes_are_remembered_by_name_when_a_guest_comes_back() {
    let mut app = app();
    app.settings.notifications.volume = 0;
    app.settings.audio.set_voice_muted("Carla", true);
    app.update(Message::Host(Msg::Start));
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "K7Q2MZ".into(),
        fingerprint: "cd".repeat(32),
    })));
    let effects = app.update(Message::Event(Event::HostGuests(
        vec![status(1, "Bea"), status(2, "Carla")],
        HostVoice::default(),
    )));
    assert_eq!(
        effects,
        [Effect::SetVoiceMuted {
            host: true,
            source: 2,
            muted: true,
        }]
    );
    let effects = app.update(Message::Host(Msg::Hear(GuestId(1), false)));
    assert_eq!(
        effects,
        [Effect::SetVoiceMuted {
            host: true,
            source: 1,
            muted: true,
        }]
    );
    assert!(app.settings.audio.voice_muted("Bea"));
    let effects = app.update(Message::Event(Event::Host(SessionEvent::GuestLeft {
        guest: GuestId(1),
        kicked: false,
    })));
    assert_eq!(
        effects,
        [Effect::SetVoiceMuted {
            host: true,
            source: 1,
            muted: false,
        }]
    );
    let effects = app.update(Message::Event(Event::HostGuests(
        vec![status(2, "Carla"), status(3, "Bea")],
        HostVoice::default(),
    )));
    assert_eq!(
        effects,
        [Effect::SetVoiceMuted {
            host: true,
            source: 3,
            muted: true,
        }]
    );
    app.update(Message::Host(Msg::Hear(GuestId(2), true)));
    assert!(!app.settings.audio.voice_muted("Carla"));
}
