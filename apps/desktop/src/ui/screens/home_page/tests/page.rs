use super::*;

#[test]
fn share_asks_for_what_can_be_shared() {
    let mut app = main_app();
    assert_eq!(
        app.update(Message::Home(Msg::Share)),
        [Effect::LoadShareOptions(SourceChoice::Screen)]
    );
    assert_eq!(app.page, Page::Host);
    assert!(app.host.refreshing);
}

#[test]
fn invite_needs_an_open_room() {
    let mut app = main_app();
    let effects = app.update(Message::Home(Msg::Invite(2)));
    assert_eq!(effects, [Effect::LoadShareOptions(SourceChoice::Screen)]);
    assert_eq!(app.page, Page::Host);
    app.page = Page::Home;
    app.host.starting = true;
    assert!(app.update(Message::Home(Msg::Invite(2))).is_empty());
    assert_eq!(app.page, Page::Home);
}

#[test]
fn server_down_blocks_share_and_join() {
    let mut app = main_app();
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: None,
        online: false,
    }));
    assert!(app.update(Message::Home(Msg::Share)).is_empty());
    assert_eq!(app.page, Page::Home);
    app.update(Message::Home(Msg::Code("K7Q2MZ".into())));
    assert!(app.update(Message::Home(Msg::Join)).is_empty());
    invited(&mut app, 3, "K7Q2MZ");
    assert!(
        app.update(Message::Home(Msg::Accept("K7Q2MZ".into())))
            .is_empty()
    );
    assert_eq!(app.invitations.len(), 1, "the invitation stays");
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: Some(10.0),
        online: true,
    }));
    assert!(
        app.update(Message::Home(Msg::Join))
            .contains(&Effect::Join("K7Q2MZ".into()))
    );
}

#[test]
fn add_friend_from_home_opens_the_field_in_friends() {
    let mut app = main_app();
    app.update(Message::Home(Msg::AddFriend));
    assert_eq!(app.page, Page::Friends);
    assert!(app.friends_page.adding);
    app.page = Page::Home;
    app.update(Message::Home(Msg::AddFriend));
    assert!(app.friends_page.adding, "it stays open");
}

#[test]
fn the_own_room_state_is_said_in_words() {
    let mut app = main_app();
    let (tone, text) = room_state(&app);
    assert_eq!(tone, Tone::Neutral);
    assert!(text.contains("closed"), "{text}");
    app.host.starting = true;
    let (tone, text) = room_state(&app);
    assert_eq!(tone, Tone::Warning);
    assert!(text.contains("Opening"), "{text}");
}

#[test]
fn add_friend_toggles_the_field() {
    let mut app = main_app();
    app.update(Message::Friends(FriendsMsg::ToggleAdd));
    assert!(app.friends_page.adding);
    app.update(Message::Friends(FriendsMsg::AddName("ana".into())));
    app.account = Some(crate::ui::app::AccountInfo {
        server: crate::ui::shots::server_entry(),
        username: "ana".into(),
        display_name: "Ana".into(),
        user_id: 1,
        device: "equipo".into(),
        fingerprint: "a1".repeat(32),
        avatar: None,
    });
    assert!(app.update(Message::Friends(FriendsMsg::Add)).is_empty());
    assert!(app.friends_page.add_error.is_some(), "not to oneself");
    app.update(Message::Friends(FriendsMsg::AddName("bea".into())));
    assert_eq!(
        app.update(Message::Friends(FriendsMsg::Add)),
        [Effect::AddFriend("bea".into())]
    );
}

#[test]
fn a_disabled_join_says_why_next_to_it() {
    let mut app = main_app();
    assert_eq!(
        join_reason(&app),
        Some(t!("home-code-reason", length = ROOM_CODE_LEN))
    );
    app.update(Message::Home(Msg::Code("K7Q2MZ".into())));
    assert_eq!(join_reason(&app), None);
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: None,
        online: false,
    }));
    assert_eq!(
        join_reason(&app),
        None,
        "offline is said once, by the notice at the top"
    );
}

#[test]
fn a_typed_code_drops_the_group_gap_and_keeps_the_cursor_at_the_end() {
    let mut app = main_app();
    assert_eq!(
        app.update(Message::Home(Msg::Code("w3r n7".into()))),
        [Effect::CursorToEnd(CODE_INPUT_ID)]
    );
    assert_eq!(app.home.code, "W3RN7");
    assert_eq!(ui::code_groups(&app.home.code).join(" "), "W3R N7");
}

#[test]
fn a_busy_inbox_join_says_why_in_words() {
    let mut app = main_app();
    assert_eq!(view::busy_reason(&app), None);
    app.host.starting = true;
    assert_eq!(view::busy_reason(&app), Some(t!("home-hosting-reason")));
}

#[test]
fn the_sample_update_is_always_newer_than_this_version() {
    use coroom_session::update::Version;
    let sample = Version::parse(&super::super::shots::next_minor()).expect("sample");
    let current = Version::parse(env!("CARGO_PKG_VERSION")).expect("current");
    assert!(sample > current, "{sample:?} vs {current:?}");
}
