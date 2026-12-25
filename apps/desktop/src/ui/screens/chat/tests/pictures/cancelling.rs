use super::*;

fn draft(app: &App) -> String {
    app.chat.draft.text().trim().to_owned()
}

fn saying(app: &mut App, text: &str) -> u64 {
    let ticket = attached(app, 1)[0];
    type_text(app, text);
    app.update(Message::Chat(Msg::Send));
    ticket
}

#[test]
fn the_bubble_goes_and_its_text_comes_back_when_the_image_is_stopped() {
    let mut app = chat_open();
    let ticket = saying(&mut app, "a long story");
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    let asked = tell(&mut app, PictureMsg::Discard(ticket));
    assert_eq!(asked, [PictureJob::Cancel(id(7))]);
    assert_eq!(app.chat.pictures.outgoing.len(), 1, "until it is stopped");
    assert!(draft(&app).is_empty());
    tell(&mut app, PictureMsg::Cancelled(id(7), true));
    assert!(app.chat.pictures.outgoing.is_empty());
    assert_eq!(draft(&app), "a long story");
    let more = text_editor::Action::Edit(text_editor::Edit::Insert('!'));
    app.chat.draft.perform(more);
    assert_eq!(draft(&app), "a long story!", "at its end");
}

#[test]
fn an_image_already_posted_keeps_its_bubble_until_it_comes_back() {
    let mut app = chat_open();
    let ticket = saying(&mut app, "too late");
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    tell(&mut app, PictureMsg::Discard(ticket));
    tell(&mut app, PictureMsg::Cancelled(id(7), false));
    assert_eq!(app.chat.pictures.outgoing.len(), 1);
    message(&mut app, with_picture(7, true));
    assert!(app.chat.pictures.outgoing.is_empty());
    assert!(draft(&app).is_empty(), "it was said");
}

#[test]
fn the_cross_works_before_the_image_has_an_id() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    assert!(tell(&mut app, PictureMsg::Discard(ticket)).is_empty());
    let late = tell(&mut app, PictureMsg::Posted(ticket, Ok(id(8))));
    assert_eq!(late, [PictureJob::Cancel(id(8))]);
    tell(&mut app, PictureMsg::Cancelled(id(8), true));
    assert!(app.chat.pictures.outgoing.is_empty());
    let ticket = saying(&mut app, "refused");
    tell(&mut app, PictureMsg::Discard(ticket));
    tell(&mut app, PictureMsg::Posted(ticket, Err("no".into())));
    assert!(app.chat.pictures.outgoing.is_empty(), "nothing to retry");
    assert_eq!(draft(&app), "refused");
}

#[test]
fn what_was_typed_meanwhile_is_not_lost() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    type_text(&mut app, "another");
    tell(&mut app, PictureMsg::Cancelled(id(7), true));
    assert_eq!(draft(&app), "another");
}

#[test]
fn a_failed_image_that_is_removed_is_forgotten_by_the_session() {
    let mut app = chat_open();
    let ticket = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(7))));
    let failed = ChatImageState::Failed(ChatImageFailure::Send);
    state(&mut app, 7, failed);
    let asked = tell(&mut app, PictureMsg::Discard(ticket));
    assert_eq!(asked, [PictureJob::Cancel(id(7))]);
    assert!(app.chat.pictures.outgoing.is_empty(), "at once");
    let ticket = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(ticket, Ok(id(8))));
    state(&mut app, 8, failed);
    tell(&mut app, PictureMsg::Retry(ticket));
    tell(&mut app, PictureMsg::Cancelled(id(8), true));
    assert_eq!(app.chat.pictures.outgoing.len(), 1, "the new try goes on");
}
