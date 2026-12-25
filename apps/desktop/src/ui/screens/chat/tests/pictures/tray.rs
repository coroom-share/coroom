use super::*;

#[test]
fn up_to_four_images_wait_in_the_tray() {
    let mut app = chat_open();
    let asked = pick(&mut app, encoded(6));
    assert!(matches!(asked.as_slice(), [PictureJob::Prepare(sources)] if sources.len() == 4));
    assert_eq!(app.chat.pictures.tray.len(), TRAY_MAX);
    assert!(!app.chat.pictures.has_room());
    assert_eq!(app.chat.error.as_deref(), Some(t!("chat-image-limit")));
    assert!(tell(&mut app, PictureMsg::Attach).is_empty(), "no room");
    let first = app.chat.pictures.tray[0].ticket;
    tell(&mut app, PictureMsg::Detach(first));
    assert_eq!(app.chat.pictures.tray.len(), 3);
    assert_eq!(app.chat.error, None);
    let ticket = picking(&mut app);
    assert!(!app.chat.pictures.can_pick());
    assert!(tell(&mut app, PictureMsg::Attach).is_empty(), "one chooser");
    let asked = tell(&mut app, PictureMsg::Picked(ticket, encoded(2)));
    assert!(matches!(asked.as_slice(), [PictureJob::Prepare(sources)] if sources.len() == 1));
    assert_eq!(app.chat.pictures.tray.len(), TRAY_MAX);
}

#[test]
fn a_file_that_is_not_an_image_leaves_and_says_why() {
    let mut app = chat_open();
    let tickets = attached(&mut app, 1);
    pick(&mut app, encoded(1));
    let bad = app.chat.pictures.tray[1].ticket;
    assert!(app.chat.pictures.preparing());
    let refused = Err(LoadError::Picture(PictureError::Unsupported));
    tell(&mut app, PictureMsg::Prepared(bad, refused));
    let left: Vec<u64> = app.chat.pictures.tray.iter().map(|a| a.ticket).collect();
    assert_eq!(left, tickets);
    assert_eq!(
        app.chat.error.as_deref(),
        Some(t!("chat-image-error-format"))
    );
    for (err, text) in [
        (PictureError::TooLarge, t!("chat-error-image-too-large")),
        (PictureError::Corrupt, t!("chat-image-error-read")),
        (PictureError::Encode, t!("chat-error-image-invalid")),
    ] {
        assert_eq!(prepare_text(&LoadError::Picture(err)), text);
    }
    let unreadable = LoadError::Unreadable("denied".into());
    assert_eq!(prepare_text(&unreadable), t!("chat-image-error-read"));
}

#[test]
fn control_v_asks_for_an_image_and_falls_back_to_the_text() {
    use iced_core::keyboard::{Key, Modifiers, key::Physical};
    let mut app = chat_open();
    let press = KeyPress {
        key: Key::Character("v".into()),
        modified_key: Key::Character("v".into()),
        physical_key: Physical::Code(iced_core::keyboard::key::Code::KeyV),
        modifiers: Modifiers::CTRL,
        text: None,
        status: text_editor::Status::Focused { is_hovered: false },
    };
    assert!(matches!(
        key_binding(press),
        Some(Binding::Custom(Message::Chat(Msg::Picture(
            PictureMsg::Paste
        ))))
    ));
    let mut nothing = |late: bool| {
        let ticket = pasting(&mut app);
        let nothing = PictureMsg::NothingToPaste { ticket, late };
        assert_eq!(
            app.update(Message::Chat(Msg::Picture(nothing))),
            [Effect::PasteText { late }]
        );
        let found = (!late).then(|| "text".to_owned());
        tell(&mut app, PictureMsg::Text { found, late });
        (
            app.chat.draft.text().trim().to_owned(),
            app.chat.error.clone(),
        )
    };
    assert_eq!(nothing(false), ("text".to_owned(), None));
    let slow = nothing(true).1;
    assert_eq!(slow.as_deref(), Some(t!("chat-image-error-read")));
}

#[test]
fn dropping_works_with_the_chat_closed_and_shows_the_target_when_open() {
    let mut app = guest_app();
    tell(&mut app, PictureMsg::Drag(DropEvent::Entered));
    assert!(!app.chat.pictures.dropping, "nothing to drop on");
    let dropped = DropEvent::Dropped(encoded(1));
    let effects = app.update(Message::Chat(Msg::Picture(PictureMsg::Drag(dropped))));
    assert!(app.chat.open, "the chat opens with the image waiting");
    assert!(effects.contains(&Effect::FocusChat(true)));
    assert!(effects.contains(&Effect::FocusWindow));
    assert_eq!(app.chat.pictures.tray.len(), 1);
    tell(&mut app, PictureMsg::Drag(DropEvent::Entered));
    assert!(app.chat.pictures.dropping);
    tell(&mut app, PictureMsg::Drag(DropEvent::Left));
    assert!(!app.chat.pictures.dropping);
    tell(&mut app, PictureMsg::Drag(DropEvent::Entered));
    let dropped = DropEvent::Dropped(encoded(1));
    tell(&mut app, PictureMsg::Drag(dropped));
    assert!(!app.chat.pictures.dropping, "the target goes with the drop");
}

#[test]
fn a_file_dropped_on_another_page_opens_the_room_of_the_host() {
    let mut app = crate::ui::app::tests::app();
    crate::ui::screens::host::shots::host_room(&mut app);
    app.update(Message::Navigate(Page::Home));
    let dropped = DropEvent::Dropped(encoded(1));
    tell(&mut app, PictureMsg::Drag(dropped));
    assert_eq!(app.page, Page::Host);
    assert_eq!(app.chat.pictures.tray.len(), 1);
}

#[test]
fn without_room_keys_nothing_is_attached() {
    let mut app = chat_open();
    app.chat.ready = false;
    assert!(tell(&mut app, PictureMsg::Attach).is_empty());
    let dropped = || PictureMsg::Drag(DropEvent::Dropped(encoded(1)));
    tell(&mut app, dropped());
    assert!(app.chat.pictures.tray.is_empty());
    assert_eq!(
        app.chat.error.as_deref(),
        Some(t!("chat-waiting-keys-short"))
    );
    let mut outside = crate::ui::app::tests::app();
    let offered = Message::Chat(Msg::Picture(dropped()));
    assert!(outside.update(offered).is_empty(), "not even the focus");
    assert_eq!(outside.chat.error, None);
}

#[test]
fn tickets_do_not_repeat_after_leaving_the_room() {
    let mut app = chat_open();
    let before = attached(&mut app, 2);
    app.chat.reset();
    assert!(app.chat.pictures.tray.is_empty());
    app.chat.ready = true;
    let after = attached(&mut app, 1);
    assert!(after[0] > before[1]);
}

#[test]
fn an_answer_of_the_room_before_is_ignored() {
    let mut app = chat_open();
    let (chooser, paste) = (picking(&mut app), pasting(&mut app));
    app.chat.reset();
    app.chat.ready = true;
    assert!(tell(&mut app, PictureMsg::Picked(chooser, encoded(1))).is_empty());
    assert!(tell(&mut app, PictureMsg::Pasted(paste, encoded(1))).is_empty());
    let (ticket, late) = (paste, false);
    let nothing = PictureMsg::NothingToPaste { ticket, late };
    let nothing = Message::Chat(Msg::Picture(nothing));
    assert!(app.update(nothing).is_empty(), "nor its text");
    assert!(app.chat.pictures.tray.is_empty());
}

#[test]
fn closing_the_chooser_goes_back_to_the_editor() {
    let mut app = chat_open();
    let ticket = picking(&mut app);
    app.update(Message::Chat(Msg::Composing(false)));
    let cancelled = Message::Chat(Msg::Picture(PictureMsg::Picked(ticket, Vec::new())));
    assert_eq!(app.update(cancelled), [Effect::FocusChat(true)]);
    assert!(app.chat.composing && app.chat.pictures.can_pick());
}

#[test]
fn what_is_not_an_image_leaves_its_place_to_the_next_one() {
    let mut app = chat_open();
    let names = ["notes.txt", "a.png", "b.png", "c.png", "d.png"];
    let files = names.map(|name| Offered::File(name.into())).to_vec();
    tell(&mut app, PictureMsg::Drag(DropEvent::Dropped(files)));
    let refused = || Err(LoadError::Picture(PictureError::Unsupported));
    let first = app.chat.pictures.tray[0].ticket;
    let next = tell(&mut app, PictureMsg::Prepared(first, refused()));
    assert!(matches!(
        next.as_slice(),
        [PictureJob::Prepare(sources)] if *sources[0].offered == Offered::File("d.png".into())
    ));
    assert_eq!(app.chat.pictures.tray.len(), TRAY_MAX);
    let error = app.chat.error.as_deref();
    assert_eq!(error, Some(t!("chat-image-error-format")));
    let last = app.chat.pictures.tray[3].ticket;
    assert!(tell(&mut app, PictureMsg::Prepared(last, refused())).is_empty());
}
