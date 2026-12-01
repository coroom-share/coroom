#[path = "common/host.rs"]
mod support;

use support::*;

#[test]
fn permissions_are_toggles_and_slots_are_exclusive() {
    let mut app = app();
    open_room(&mut app);
    let effects = app.update(Message::Host(Msg::Keyboard(GuestId(1), true)));
    assert!(matches!(
        &effects[..],
        [Effect::SetPermissions(GuestId(1), p)] if p.keyboard_mouse && p.gamepad_slot.is_none()
    ));
    let effects = app.update(Message::Host(Msg::Pad(GuestId(1), PadSlot(Some(2)))));
    assert!(
        matches!(&effects[..], [Effect::SetPermissions(_, p)] if p.gamepad_slot == Some(2) && p.keyboard_mouse)
    );
    assert!(
        app.update(Message::Host(Msg::Pad(GuestId(2), PadSlot(Some(2)))))
            .is_empty()
    );
    assert!(app.toasts.iter().any(|t| t.text.contains("Player 2")));
    let effects = app.update(Message::Host(Msg::PadOn(GuestId(2), true)));
    let [Effect::SetPermissions(GuestId(2), p)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    assert!(p.gamepad_slot.is_some() && p.gamepad_slot != Some(2));
    let effects = app.update(Message::Host(Msg::PadOn(GuestId(2), false)));
    assert!(matches!(&effects[..], [Effect::SetPermissions(_, p)] if p.gamepad_slot.is_none()));
    app.update(Message::Host(Msg::Kick(GuestId(2))));
    assert!(matches!(&app.dialog, Some(Dialog::Kick { name, .. }) if name == "Carla"));
    assert_eq!(
        app.update(Message::ConfirmDialog),
        [Effect::Kick(GuestId(2))]
    );
    assert_eq!(
        app.update(Message::Host(Msg::Pause(true))),
        [Effect::PauseInput(true)]
    );
}

#[test]
fn guests_joining_and_leaving_are_announced() {
    let mut app = app();
    open_room(&mut app);
    let effects = app.update(Message::Event(Event::Host(SessionEvent::GuestJoined {
        guest: GuestId(3),
        user: 13,
        name: "Dani".into(),
        fingerprint: "ef".repeat(32),
        safety_number: coroom_transport::crypto::SafetyNumber::between(&[1; 32], &[3; 32]),
        permissions: Permissions::VIEW_ONLY,
    })));
    assert_eq!(
        effects,
        [Effect::Sound(
            coroom_desktop::ui::settings::SoundEvent::MemberJoined
        )],
        "solo el aviso de que entra alguien"
    );
    assert_eq!(
        app.flush_settings(),
        Some(Effect::SaveSettings),
        "se recuerda su número de seguridad"
    );
    assert_eq!(app.settings.peers[0].name, "Dani");
    app.update(Message::Event(Event::Host(SessionEvent::GuestLeft {
        guest: GuestId(1),
        kicked: true,
    })));
    assert!(app.toasts.iter().any(|t| t.text.contains("Bea was kicked")));
    assert_eq!(app.host.room.as_ref().map(|r| r.guests.len()), Some(1));
    let effects = app.update(Message::Event(Event::HostEnded(None)));
    assert!(app.host.room.is_none());
    assert!(effects.is_empty(), "sin cuenta no hay sala de espera");
}
