use super::*;

#[test]
fn escape_closes_the_top_layer_first() {
    let mut app = signed_in();
    app.update(Message::Navigate(Page::Friends));
    app.update(Message::Friends(friends::Msg::ToggleAdd));
    app.diagnostics.open = true;
    app.dialog = Some(Dialog::SignOut);
    app.update(Message::Shortcut(Shortcut::Escape));
    assert_eq!(app.dialog, None);
    assert!(app.diagnostics.open, "one layer at a time");
    app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.diagnostics.open);
    assert!(app.friends_page.adding);
    app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.friends_page.adding, "Esc folds 'Add friend'");
    assert_eq!(app.page, Page::Friends, "and the page does not change");
}

#[test]
fn the_room_stays_open_across_destinations() {
    let mut app = app();
    crate::ui::screens::host::shots::host_room(&mut app);
    assert!(app.host.is_open());
    for page in [Page::Home, Page::Friends, Page::Settings, Page::Account] {
        let effects = app.update(Message::Navigate(page));
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::StopHost)),
            "{page:?}: {effects:?}"
        );
        assert!(app.host.is_open(), "{page:?}: the room stays");
    }
    app.update(Message::Shortcut(Shortcut::Go(Page::Host)));
    assert_eq!(app.page, Page::Host);
    assert!(app.host.room.is_some());
    assert_eq!(app.page_title(), t!("app-room"));
}

#[test]
fn taking_over_the_room_says_so() {
    use coroom_session::remote::SessionEvent;
    let mut app = app();
    app.account = Some(account());
    crate::ui::screens::guest::start(&mut app, "K7Q2MZ".into());
    app.update(Message::Event(Event::GuestStarted(Ok(
        crate::ui::video::VideoFeed::detached(),
    ))));
    app.update(Message::Event(Event::Guest(SessionEvent::Joined {
        host_name: "Bea".to_owned(),
        host_fingerprint: "b7".repeat(32),
        safety_number: crate::ui::shots::safety(),
    })));
    app.update(Message::Event(Event::Guest(SessionEvent::HandoffOffered)));
    app.update(Message::ConfirmDialog);
    app.update(Message::Event(Event::HostStarted(Ok(
        crate::ui::video::VideoFeed::detached(),
    ))));
    app.update(Message::Event(Event::Host(SessionEvent::RoomCreated {
        code: "NEWRM2".into(),
        fingerprint: "ab".repeat(32),
    })));
    app.toasts.clear();
    app.update(Message::Event(Event::Guest(SessionEvent::MoveToRoom {
        code: "NEWRM2".into(),
        host_name: "Ana".into(),
    })));
    app.update(Message::Event(Event::GuestEnded(None)));
    assert_eq!((app.screen, app.page), (Screen::Main, Page::Host));
    assert!(
        app.toasts
            .iter()
            .any(|toast| toast.text == t!("app-now-you-are-host")),
        "{:?}",
        app.toasts
    );
}

#[test]
fn update_checks_are_scheduled_and_answered() {
    let mut app = app();
    app.update.updater = Updater::new(
        crate::update::Channel::Notice(crate::update::NoticeOnly::Unpackaged),
        true,
    );
    app.schedule_update_check(true);
    if crate::update::disabled_by_env() {
        assert!(app.update(Message::Tick).is_empty());
        return;
    }
    assert_eq!(app.update(Message::Tick), [Effect::CheckUpdates]);
    assert!(app.update.checking);
    assert!(app.update(Message::Tick).is_empty(), "only one at a time");
    let update = Release::new("0.2.0");
    let effects = app.update(Message::Event(Event::UpdateChecked {
        result: Ok(Some(update.clone())),
        at: 1_790_000_000,
    }));
    assert_eq!(effects, [Effect::SaveSettings], "this copy only notifies");
    assert_eq!(app.settings.updates.last_check, Some(1_790_000_000));
    assert_eq!(app.update.updater.release(), Some(&update));
    assert_eq!(
        app.update.updater.home_notice(),
        crate::update::HomeNotice::Available
    );
    assert!(app.toasts.is_empty(), "the automatic one does not disturb");
    let next = app.update.next_check.expect("next check");
    assert_eq!(next - app.now, Duration::from_secs(24 * 3600));
    assert_eq!(app.next_tick(), Some(next));
    assert_eq!(
        app.update(Message::OpenUrl(update.url.clone())),
        [Effect::OpenUrl(update.url)]
    );
    assert_eq!(app.check_updates(true), [Effect::CheckUpdates]);
    app.update(Message::Event(Event::UpdateChecked {
        result: Err("no network".to_owned()),
        at: 1_790_000_100,
    }));
    assert!(
        app.toasts
            .iter()
            .any(|t| t.text == t!("app-could-not-check-err") && !t.text.contains("no network"))
    );
    assert!(app.update.updater.release().is_some());
    assert_eq!(app.settings.updates.last_check, Some(1_790_000_000));
    app.settings.updates.check = false;
    app.schedule_update_check(true);
    assert_eq!(app.update.next_check, None);
    assert!(app.check_updates(false).is_empty());
}
