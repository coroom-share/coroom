use super::*;

#[test]
fn history_replaces_and_messages_append() {
    let mut app = guest_app();
    message(&mut app, line(0, "Bea", "hello", false));
    app.update(Message::Event(Event::Guest(SessionEvent::ChatHistory {
        messages: vec![line(0, "Bea", "one", false), line(2, "Carla", "two", false)],
    })));
    let texts: Vec<&str> = app
        .chat
        .entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Message { line, .. } => Some(line.text.as_str()),
            Entry::System { .. } => None,
        })
        .collect();
    assert_eq!(texts, ["one", "two"], "the history replaces");
    assert_eq!(app.chat.unread, 1, "the history does not count as new");
    message(&mut app, line(2, "Carla", "three", false));
    assert!(matches!(
        app.chat.entries.last(),
        Some(Entry::Message { line, clock, .. }) if line.text == "three" && clock == "21:02"
    ));
}

#[test]
fn unread_and_bubbles_with_the_panel_closed() {
    let mut app = guest_app();
    let effects = message(&mut app, line(0, "Bea", "one", false));
    assert_eq!(
        effects,
        [Effect::Sound(SoundEvent::ChatMessage)],
        "with the panel closed it sounds"
    );
    for n in 0..4 {
        message(&mut app, line(2, "Carla", &format!("{n}"), false));
    }
    assert_eq!(app.chat.unread, 5);
    assert_eq!(app.chat.bubbles.len(), 5);
    assert!(bubbles(&app).is_some());
    assert_eq!(app.chat.next_tick(app.now), Some(app.now + BUBBLE_LIFE));
    app.now += BUBBLE_LIFE;
    app.update(Message::Tick);
    assert!(app.chat.bubbles.is_empty());
    assert_eq!(app.chat.unread, 5, "the counter stays until opening");
    let effects = app.update(Message::Chat(Msg::Open));
    assert_eq!(effects, [Effect::FocusChat(true)]);
    assert_eq!(app.chat.unread, 0);
    assert!(app.chat.composing);
    assert_eq!(app.guest.as_ref().and_then(|g| g.panel), Some(Tab::Chat));
    let effects = message(&mut app, line(0, "Bea", "four", false));
    assert!(effects.is_empty());
    assert_eq!(app.chat.unread, 0);
    assert!(app.chat.bubbles.is_empty());
    app.update(Message::Chat(Msg::Close));
    assert!(message(&mut app, line(1, "Ana", "mío", true)).is_empty());
    assert_eq!(app.chat.unread, 0);
}

#[test]
fn notifications_only_without_window_focus() {
    let mut app = guest_app();
    app.settings.notifications.chat_message.tone = SoundChoice::Off;
    app.update(Message::Chat(Msg::Open));
    assert!(message(&mut app, line(0, "Bea", "hello", false)).is_empty());
    app.update(Message::WindowFocused(false));
    let effects = message(&mut app, line(2, "Carla", "¿estás?", false));
    assert_eq!(
        effects,
        [Effect::ChatNotify {
            title: "Carla · Bea’s room".into(),
            body: "¿estás?".into()
        }]
    );
    app.settings.room.chat_notifications = false;
    assert!(message(&mut app, line(2, "Carla", "otra", false)).is_empty());
}

#[test]
fn a_message_sounds_for_the_host_away_from_the_room_page() {
    let mut app = app();
    crate::ui::screens::host::shots::host_room(&mut app);
    app.update(Message::Chat(Msg::Toggle));
    assert!(app.chat.composing);
    let say = |app: &mut App| {
        let line = line(2, "Carla", "hello", false);
        app.update(Message::Event(Event::Host(SessionEvent::ChatMessage(line))))
    };
    assert!(say(&mut app).is_empty(), "on screen it does not sound");
    app.update(Message::Navigate(Page::Home));
    assert_eq!(say(&mut app), [Effect::Sound(SoundEvent::ChatMessage)]);
    assert_eq!(app.chat.unread, 1);
}

#[test]
fn sending_waits_for_the_echo_and_shows_errors() {
    let mut app = guest_app();
    assert!(
        app.update(Message::Chat(Msg::Send)).is_empty(),
        "empty does not send"
    );
    type_text(&mut app, "   \n ");
    assert!(
        app.update(Message::Chat(Msg::Send)).is_empty(),
        "only spaces neither"
    );
    type_text(&mut app, "  hello\n");
    assert_eq!(
        app.update(Message::Chat(Msg::Send)),
        [Effect::SendChat("hello".into()), Effect::ChatToEnd]
    );
    assert!(app.chat.draft.text().trim().is_empty(), "the field empties");
    assert!(
        !app.chat
            .entries
            .iter()
            .any(|entry| matches!(entry, Entry::Message { .. })),
        "it is not drawn until it comes back"
    );
    let reason = ChatError::too_fast(Duration::from_secs(3));
    app.update(Message::Event(Event::ChatFailed(
        crate::remote::session_text(&SessionError::Chat(reason)),
    )));
    assert!(
        app.chat
            .error
            .as_deref()
            .is_some_and(|e| e.contains("Wait 3 s"))
    );
    assert_eq!(app.chat.draft.text().trim(), "hello");
    app.update(Message::Chat(Msg::Edit(text_editor::Action::Edit(
        text_editor::Edit::Insert('!'),
    ))));
    assert_eq!(app.chat.error, None);
    type_text(&mut app, &"a".repeat(CHAT_TEXT_MAX_CHARS + 1));
    assert!(app.update(Message::Chat(Msg::Send)).is_empty());
    assert!(app.chat.error.is_some());
}
