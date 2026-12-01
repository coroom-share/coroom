use super::*;

#[test]
fn every_other_voice_has_a_volume_remembered_by_name_but_not_yours() {
    let mut app = app();
    app.settings.audio.set_voice_volume("Carla", 60);
    app.settings.audio.set_voice_volume("Ana", 40);
    shots::video(&mut app);
    let member = |guest: u32, leaf: u32, name: &str, you: bool| RoomMember {
        guest,
        leaf,
        name: name.to_owned(),
        you,
        user: u64::from(guest) + 1,
        avatar: None,
    };
    let members = vec![
        member(0, 0, "Bea", false),
        member(1, 1, "Ana", true),
        member(2, 2, "Carla", false),
    ];
    let effects = app.update(Message::Event(Event::Guest(SessionEvent::Members(
        members.clone(),
    ))));
    assert_eq!(
        effects,
        [Effect::SetVoiceGain {
            host: false,
            source: 2,
            gain: 0.6,
        }],
        "el recordado de Carla, nunca el de uno mismo"
    );
    let state = app.guest.as_ref().expect("invitado");
    assert_eq!(
        (state.volume(0), state.volume(1), state.volume(2)),
        (100, 100, 60)
    );
    let mut order: Vec<&RoomMember> = members.iter().collect();
    order.sort_by_key(|member| member_order(member));
    let names: Vec<&str> = order.iter().map(|member| member.name.as_str()).collect();
    assert_eq!(names, ["Ana", "Bea", "Carla"]);
    assert_eq!(
        app.update(Message::Guest(Msg::MicVolume(150))),
        [Effect::SetMicGain {
            host: false,
            gain: 1.5,
        }]
    );
    assert_eq!(app.settings.audio.mic_volume, 150);
    app.flush_settings();
    app.update(Message::Guest(Msg::MicVolumeDone));
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    let effects = app.update(Message::Guest(Msg::Volume(0, 150)));
    assert_eq!(
        effects,
        [Effect::SetVoiceGain {
            host: false,
            source: 0,
            gain: 1.5,
        }]
    );
    assert_eq!(
        app.settings.audio.voice_volume("Bea"),
        100,
        "aún no se soltó"
    );
    assert!(app.update(Message::Guest(Msg::VolumeDone(0))).is_empty());
    assert_eq!(app.settings.audio.voice_volume("Bea"), 150);
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    assert!(app.update(Message::Guest(Msg::Volume(1, 20))).is_empty());
    assert_eq!(app.guest.as_ref().expect("invitado").volume(1), 100);
    app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(0, 0, "Bea", false),
        member(1, 1, "Ana", true),
    ]))));
    let state = app.guest.as_ref().expect("invitado");
    assert!(!state.volumes.contains_key(&2));
    assert_eq!(state.volume(0), 150);
}

#[test]
fn local_mutes_are_remembered_by_name_across_reconnections() {
    let mut app = app();
    app.settings.notifications.volume = 0;
    shots::video(&mut app);
    let member = |leaf: u32, name: &str, you: bool| RoomMember {
        guest: leaf,
        leaf,
        name: name.to_owned(),
        you,
        user: u64::from(leaf) + 1,
        avatar: None,
    };
    app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(0, "Bea", false),
        member(1, "Ana", true),
        member(2, "Carla", false),
    ]))));
    let effects = app.update(Message::Guest(Msg::Hear(2, false)));
    assert_eq!(
        effects,
        [Effect::SetVoiceMuted {
            host: false,
            source: 2,
            muted: true,
        }]
    );
    assert!(app.settings.audio.voice_muted("Carla"));
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    let effects = app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(0, "Bea", false),
        member(1, "Ana", true),
    ]))));
    assert_eq!(
        effects,
        [Effect::SetVoiceMuted {
            host: false,
            source: 2,
            muted: false,
        }]
    );
    let effects = app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
        member(0, "Bea", false),
        member(1, "Ana", true),
        member(4, "Carla", false),
    ]))));
    assert_eq!(
        effects,
        [Effect::SetVoiceMuted {
            host: false,
            source: 4,
            muted: true,
        }]
    );
    assert!(app.guest.as_ref().expect("invitado").muted.contains(&4));
    app.update(Message::Guest(Msg::Hear(4, true)));
    assert!(!app.settings.audio.voice_muted("Carla"));
    assert!(
        app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
            member(0, "Bea", false),
            member(1, "Ana", true),
            member(4, "Carla", false),
        ]))))
        .is_empty()
    );
}
