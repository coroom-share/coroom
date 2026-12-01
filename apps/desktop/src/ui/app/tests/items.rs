use super::*;

#[test]
fn the_window_composes_the_guest_and_preview_feeds() {
    let mut app = app();
    assert!(app.feeds().is_empty());
    assert!(!app.room_open());
    crate::ui::screens::guest::start(&mut app, "K7Q2MZ".into());
    let feed = crate::ui::video::VideoFeed::detached();
    app.update(Message::Event(Event::GuestStarted(Ok(Arc::clone(&feed)))));
    let feeds = app.feeds();
    assert_eq!(feeds.len(), 1);
    assert!(Arc::ptr_eq(
        &feeds[0],
        &app.guest.as_ref().expect("guest").feed
    ));
    assert!(app.room_open(), "a guest is in a room");

    let mut host = super::app();
    crate::ui::screens::host::shots::host_room(&mut host);
    assert!(host.room_open());
    let preview = host.host.preview().expect("preview");
    assert!(host.feeds().iter().any(|feed| Arc::ptr_eq(feed, &preview)));
}

#[test]
fn the_preview_visibility_is_only_said_with_the_room_open() {
    let mut app = signed_in();
    assert_eq!(app.preview_visibility(), None);
    crate::ui::screens::host::shots::host_room(&mut app);
    app.update(Message::Navigate(Page::Host));
    assert_eq!(
        app.preview_visibility(),
        Some(Effect::PreviewVisible(app.preview_visible()))
    );
    app.update(Message::Navigate(Page::Home));
    assert_eq!(
        app.preview_visibility(),
        Some(Effect::PreviewVisible(false))
    );
}

#[test]
fn the_live_ring_pulses_once_after_going_live() {
    let mut app = app();
    assert_eq!(app.live_pulse(), None);
    app.live_since = Some(app.now);
    assert_eq!(app.live_pulse(), Some(0.0));
    app.now += Duration::from_secs(60);
    assert_eq!(app.live_pulse(), None, "the pulse ends");
}

#[test]
fn pages_slide_in_from_their_side() {
    let mut app = signed_in();
    assert_eq!(app.page_offset(), 0.0, "at rest");
    app.update(Message::Navigate(Page::Friends));
    assert!(app.page_offset() > 0.0, "a lower page comes from below");
    app.now += Duration::from_secs(60);
    assert_eq!(app.page_offset(), 0.0);
    app.update(Message::Navigate(Page::Home));
    assert!(app.page_offset() < 0.0, "a higher page comes from above");
}

#[test]
fn the_own_lamp_follows_the_server() {
    let mut app = app();
    assert_eq!(app.own_lamp(), None);
    app.server_status.online = Some(true);
    assert_eq!(app.own_lamp(), Some(Tone::Success));
    app.server_status.online = Some(false);
    assert_eq!(app.own_lamp(), Some(Tone::Neutral));
}

#[test]
fn only_settings_has_a_subtitle() {
    let mut app = signed_in();
    assert_eq!(app.page_subtitle(), None);
    app.update(Message::Navigate(Page::Settings));
    assert!(app.page_subtitle().is_some_and(|text| !text.is_empty()));
}

#[test]
fn loads_pages_and_ends_say_what_they_hold() {
    assert_eq!(Load::Loaded(3).loaded(), Some(&3));
    assert_eq!(Load::<u8>::Idle.loaded(), None);
    assert!(Load::<u8>::Loading.is_loading());
    assert!(!Load::Loaded(3).is_loading());
    let pages = [
        Page::Home,
        Page::Friends,
        Page::Host,
        Page::Settings,
        Page::Account,
    ];
    let orders: Vec<usize> = pages.into_iter().map(Page::order).collect();
    assert_eq!(orders, [0, 1, 2, 3, 4]);
    let end = GuestEnd::other("stopped");
    assert_eq!(end.kind, EndKind::Other);
    assert_eq!(end.text, "stopped");
}
