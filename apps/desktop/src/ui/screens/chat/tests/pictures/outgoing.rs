use super::*;

#[test]
fn each_image_is_a_message_and_the_text_goes_with_the_first() {
    let mut app = chat_open();
    let tickets = attached(&mut app, 2);
    type_text(&mut app, " look \n");
    let sent = jobs(app.update(Message::Chat(Msg::Send)));
    assert_eq!(
        parcels(&sent),
        [(tickets[0], "look".to_owned()), (tickets[1], String::new())]
    );
    assert!(app.chat.pictures.tray.is_empty());
    assert!(app.chat.draft.text().trim().is_empty());
    let waiting = &app.chat.pictures.outgoing;
    assert_eq!(waiting.len(), 2);
    assert_eq!(app.chat.pictures.progress(&waiting[0]), 0.0);
}

#[test]
fn an_image_goes_without_text_but_not_with_a_text_too_long() {
    let mut app = chat_open();
    attached(&mut app, 1);
    type_text(&mut app, &"a".repeat(CHAT_TEXT_MAX_CHARS + 1));
    assert!(app.update(Message::Chat(Msg::Send)).is_empty());
    assert!(app.chat.error.is_some());
    assert_eq!(app.chat.pictures.tray.len(), 1);
    type_text(&mut app, "  ");
    let sent = jobs(app.update(Message::Chat(Msg::Send)));
    assert_eq!(parcels(&sent).len(), 1);
}

#[test]
fn the_bubble_follows_the_upload_and_becomes_the_message() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    let (sent, total) = (50, 200);
    state(&mut app, 7, ChatImageState::Sending { sent, total });
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    let pictures = &app.chat.pictures;
    assert_eq!(pictures.progress(&pictures.outgoing[0]), 0.25);
    assert!(app.chat.entries.is_empty());
    message(&mut app, with_picture(7, true));
    assert!(app.chat.pictures.outgoing.is_empty());
    assert_eq!(app.chat.entries.len(), 1);
    assert!(app.chat.pictures.is_ready(id(7)));
    let seen = app.chat.pictures.seen(id(7)).expect("image");
    assert!(seen.still.here().is_some(), "not decoded again");
}

#[test]
fn the_echo_may_come_before_the_answer_of_the_send() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    message(&mut app, with_picture(7, true));
    assert_eq!(app.chat.pictures.outgoing.len(), 1);
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    assert!(app.chat.pictures.outgoing.is_empty());
    assert!(app.chat.pictures.is_ready(id(7)));
}

#[test]
fn a_text_on_its_way_comes_back_if_it_fails_after_an_image_arrived() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    type_text(&mut app, "hello");
    app.update(Message::Chat(Msg::Send));
    message(&mut app, with_picture(7, true));
    app.update(Message::Event(Event::ChatFailed("no".into())));
    assert_eq!(app.chat.draft.text().trim(), "hello");
}

#[test]
fn a_failed_image_is_sent_again_or_removed() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    let refused = ChatImageState::Failed(ChatImageFailure::Send);
    state(&mut app, 7, refused);
    let failed = |app: &App| app.chat.pictures.outgoing[0].failed.clone();
    assert_eq!(failed(&app).as_deref(), Some(t!("chat-image-error-send")));
    let again = tell(&mut app, PictureMsg::Retry(ticket));
    let forgotten = PictureJob::Cancel(id(7));
    assert!(matches!(again.as_slice(), [PictureJob::Send(_), old] if *old == forgotten));
    assert_eq!(failed(&app), None);
    state(&mut app, 8, ChatImageState::Failed(ChatImageFailure::Send));
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(8))));
    assert!(failed(&app).is_some(), "refused before it had an id");
    tell(&mut app, PictureMsg::Retry(ticket));
    let slow = PictureMsg::Posted(ticket, Err("Too fast.".into()));
    tell(&mut app, slow);
    assert_eq!(failed(&app).as_deref(), Some("Too fast."));
    assert!(tell(&mut app, PictureMsg::Discard(ticket)).is_empty());
    assert!(app.chat.pictures.outgoing.is_empty());
}

#[test]
fn an_own_image_is_ready_although_its_bubble_is_gone() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    tell(&mut app, PictureMsg::Cancelled(id(7), true));
    assert!(app.chat.pictures.outgoing.is_empty());
    message(&mut app, with_picture(7, true));
    assert!(app.chat.pictures.is_ready(id(7)));
}

#[test]
fn a_progress_that_comes_after_the_message_changes_nothing() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    message(&mut app, with_picture(7, true));
    state(&mut app, 7, ChatImageState::Ready);
    let (sent, total) = (0, 200);
    state(&mut app, 7, ChatImageState::Sending { sent, total });
    assert!(app.chat.pictures.is_ready(id(7)));
}

#[test]
fn an_image_that_fails_unseen_is_told_once() {
    let mut app = chat_open();
    let first = sending(&mut app);
    let second = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(first, Ok(id(1))));
    tell(&mut app, PictureMsg::Posted(second, Ok(id(2))));
    app.toasts.clear();
    let failed = ChatImageState::Failed(ChatImageFailure::Send);
    state(&mut app, 1, failed);
    assert!(app.toasts.is_empty(), "the bubble says it");
    app.update(Message::Chat(Msg::Close));
    state(&mut app, 2, failed);
    state(&mut app, 2, failed);
    let told: Vec<&str> = app.toasts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(told, [t!("chat-image-error-unsent")]);
}
