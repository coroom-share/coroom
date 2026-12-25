use super::*;

#[test]
fn sending_before_the_image_is_prepared_waits_for_it() {
    let mut app = chat_open();
    pick(&mut app, encoded(1));
    type_text(&mut app, "hello");
    assert!(app.update(Message::Chat(Msg::Send)).is_empty());
    assert_eq!(app.chat.draft.text().trim(), "hello", "nothing left yet");
    let ticket = app.chat.pictures.tray[0].ticket;
    let sent = tell(&mut app, PictureMsg::Prepared(ticket, Ok(ready())));
    assert_eq!(parcels(&sent), [(ticket, "hello".to_owned())]);
    pick(&mut app, encoded(1));
    app.update(Message::Chat(Msg::Send));
    let ticket = app.chat.pictures.tray[0].ticket;
    let refused = Err(LoadError::Picture(PictureError::Corrupt));
    assert!(tell(&mut app, PictureMsg::Prepared(ticket, refused)).is_empty());
    let ticket = attached(&mut app, 1)[0];
    assert_eq!(
        app.chat.pictures.tray[0].ticket, ticket,
        "it does not leave"
    );
}

#[test]
fn what_comes_after_enter_does_not_leave_with_what_waits() {
    let later = |app: &mut App| {
        pick(app, encoded(1));
        type_text(app, "hello");
        assert!(app.update(Message::Chat(Msg::Send)).is_empty());
    };
    let finish = |app: &mut App| {
        let waiting: Vec<u64> = app.chat.pictures.tray.iter().map(|a| a.ticket).collect();
        waiting
            .into_iter()
            .flat_map(|ticket| tell(app, PictureMsg::Prepared(ticket, Ok(ready()))))
            .count()
    };
    let mut app = chat_open();
    later(&mut app);
    let more = text_editor::Action::Edit(text_editor::Edit::Insert('!'));
    app.update(Message::Chat(Msg::Edit(more)));
    assert_eq!(finish(&mut app), 0, "still writing");
    let mut app = chat_open();
    later(&mut app);
    pick(&mut app, encoded(1));
    assert_eq!(finish(&mut app), 0, "one more image");
    let mut app = chat_open();
    later(&mut app);
    let ticket = app.chat.pictures.tray[0].ticket;
    tell(&mut app, PictureMsg::Detach(ticket));
    pick(&mut app, encoded(1));
    assert_eq!(finish(&mut app), 0, "another image");
}
