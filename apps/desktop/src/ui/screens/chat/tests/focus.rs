use super::*;

#[test]
fn escape_returns_the_keyboard_without_closing() {
    let mut app = guest_app();
    app.update(Message::Chat(Msg::Toggle));
    assert!(app.chat.composing && app.chat.open);
    assert!(app.chat.takes_escape());
    assert_eq!(
        app.update(Message::Shortcut(crate::ui::app::Shortcut::Escape)),
        [Effect::FocusChat(false)]
    );
    assert!(!app.chat.composing);
    assert!(app.chat.open, "the panel stays open");
    assert!(!app.chat.takes_escape());
    assert_eq!(
        app.update(Message::Chat(Msg::Toggle)),
        [Effect::FocusChat(true)]
    );
    assert_eq!(
        app.update(Message::Chat(Msg::Toggle)),
        [Effect::FocusChat(false)]
    );
    assert!(!app.chat.open);
    assert_eq!(app.guest.as_ref().and_then(|g| g.panel), None);
}

#[test]
fn opening_in_immersive_mode_releases_the_mouse() {
    let mut app = guest_app();
    if let Some(state) = app.guest.as_mut() {
        state.immersive = true;
    }
    assert_eq!(
        app.update(Message::Chat(Msg::Toggle)),
        [Effect::SetImmersive(false), Effect::FocusChat(true)]
    );
}

#[test]
fn clearing_and_system_lines() {
    let mut app = app();
    app.chat.set_utc_offset(0, app.now);
    let mut guest_app = guest_app();
    let member = |guest: u32, name: &str, you: bool| RoomMember {
        guest,
        leaf: guest,
        name: name.into(),
        you,
        user: u64::from(guest) + 1,
        avatar: None,
    };
    let members = |list: Vec<RoomMember>| Message::Event(Event::Guest(SessionEvent::Members(list)));
    guest_app.update(members(vec![
        member(0, "Bea", false),
        member(1, "Ana", true),
    ]));
    guest_app.update(members(vec![
        member(0, "Bea", false),
        member(1, "Ana", true),
        member(2, "Carla", false),
    ]));
    guest_app.update(members(vec![
        member(0, "Bea", false),
        member(1, "Ana", true),
    ]));
    let system: Vec<String> = guest_app
        .chat
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::System { spans, .. } => {
                Some(spans.iter().map(|(t, _)| t.as_str()).collect::<String>())
            }
            Entry::Message { .. } => None,
        })
        .collect();
    assert_eq!(
        system,
        [
            "You joined the room",
            "Carla joined the room",
            "Carla left the room"
        ]
    );
    let mut stats = guest::shots::sample_stats();
    stats.allowed = Allowed::default();
    guest_app.update(Message::Event(Event::GuestStats(Box::new(stats.clone()))));
    stats.allowed.keyboard_mouse = true;
    guest_app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    assert!(matches!(
        guest_app.chat.entries.last(),
        Some(Entry::System { spans, .. })
            if spans.iter().any(|(t, bold)| *bold && t == "keyboard and mouse")
    ));
    message(&mut guest_app, line(0, "Bea", "hello", false));
    guest_app.update(Message::Event(Event::Guest(SessionEvent::ChatCleared)));
    assert_eq!(guest_app.chat.entries.len(), 1);
    assert_eq!(guest_app.chat.unread, 0);
    app.update(Message::Chat(Msg::AskClear));
    assert!(
        !app.chat.confirm_clear,
        "without a room there is nothing to clear"
    );
    assert!(app.update(Message::Chat(Msg::ConfirmClear)).is_empty());
    app.update(Message::Event(Event::Host(SessionEvent::GuestJoined {
        guest: GuestId(3),
        user: 9,
        name: "Ana".into(),
        fingerprint: "ab".repeat(32),
        safety_number: coroom_transport::crypto::SafetyNumber::between(&[1; 32], &[2; 32]),
        permissions: Permissions::VIEW_ONLY,
    })));
    app.update(Message::Event(Event::Host(SessionEvent::GuestLeft {
        guest: GuestId(3),
        kicked: true,
    })));
    assert!(matches!(
        app.chat.entries.last(),
        Some(Entry::System { spans, .. }) if spans.iter().any(|(t, _)| t.contains("You kicked"))
    ));
}
