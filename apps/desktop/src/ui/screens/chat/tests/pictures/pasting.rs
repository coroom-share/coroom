use super::*;

fn read(found: &str, late: bool) -> Message {
    let found = (!found.is_empty()).then(|| found.to_owned());
    Message::Chat(Msg::Picture(PictureMsg::Text { found, late }))
}

fn write(app: &mut App, words: &str) {
    type_text(app, words);
    let end = text_editor::Action::Move(text_editor::Motion::DocumentEnd);
    app.chat.draft.perform(end);
}

fn enter(app: &mut App) -> Vec<Effect> {
    app.update(Message::Chat(Msg::Send))
}

fn said(words: &str) -> [Effect; 2] {
    [Effect::SendChat(words.into()), Effect::ChatToEnd]
}

fn develop_all(app: &mut App) -> Vec<(u64, String)> {
    let waiting: Vec<u64> = app.chat.pictures.tray.iter().map(|a| a.ticket).collect();
    let sent: Vec<PictureJob> = waiting
        .into_iter()
        .flat_map(|ticket| tell(app, PictureMsg::Prepared(ticket, Ok(ready()))))
        .collect();
    parcels(&sent)
}

#[test]
fn enter_right_after_pasting_waits_for_what_is_pasted() {
    let mut app = chat_open();
    write(&mut app, "look ");
    let ticket = pasting(&mut app);
    assert!(enter(&mut app).is_empty());
    tell(&mut app, PictureMsg::Pasted(ticket, encoded(1)));
    let sent = develop_all(&mut app);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1, "look");
    write(&mut app, "look ");
    pasting(&mut app);
    assert!(enter(&mut app).is_empty());
    assert_eq!(app.update(read("it", false)), said("look it"));
}

#[test]
fn a_second_enter_does_not_wait_for_the_clipboard() {
    let mut app = chat_open();
    write(&mut app, "stuck");
    pasting(&mut app);
    assert!(enter(&mut app).is_empty());
    assert_eq!(enter(&mut app), said("stuck"));
    app.update(read("", true));
    assert_eq!(app.chat.error, None, "nobody waits for it any more");
    pick(&mut app, encoded(1));
    let ticket = pasting(&mut app);
    assert!(enter(&mut app).is_empty() && enter(&mut app).is_empty());
    assert_eq!(develop_all(&mut app).len(), 1, "only its image was needed");
    tell(&mut app, PictureMsg::Pasted(ticket, encoded(1)));
    assert_eq!(app.chat.pictures.tray.len(), 1, "the late one is not lost");
}

#[test]
fn only_one_paste_at_a_time_reads_the_clipboard() {
    let mut app = chat_open();
    let first = pasting(&mut app);
    assert!(tell(&mut app, PictureMsg::Paste).is_empty(), "a key held");
    tell(&mut app, PictureMsg::Pasted(first, encoded(1)));
    let second = pasting(&mut app);
    app.now += Duration::from_secs(3);
    let third = pasting(&mut app);
    let given_up = PictureMsg::Pasted(second, encoded(1));
    assert!(tell(&mut app, given_up).is_empty(), "it never answered");
    tell(&mut app, PictureMsg::Pasted(third, encoded(1)));
    assert_eq!(app.chat.pictures.tray.len(), 2);
}

#[test]
fn an_image_that_does_not_come_keeps_the_message_and_says_why() {
    for nothing in [None, Some(String::new())] {
        let mut app = chat_open();
        write(&mut app, "look");
        pasting(&mut app);
        assert!(enter(&mut app).is_empty());
        let found = PictureMsg::Text {
            found: nothing,
            late: true,
        };
        assert!(tell(&mut app, found).is_empty());
        assert_eq!(app.chat.draft.text().trim(), "look");
        let error = app.chat.error.as_deref();
        assert_eq!(error, Some(t!("chat-image-error-read")));
    }
}

#[test]
fn images_left_out_keep_the_message_waiting_for_another_enter() {
    let mut app = chat_open();
    attached(&mut app, 3);
    let ticket = pasting(&mut app);
    assert!(enter(&mut app).is_empty());
    let files = ["a.png", "b.png"].map(|name| Offered::File(name.into()));
    tell(&mut app, PictureMsg::Pasted(ticket, files.to_vec()));
    assert_eq!(app.chat.pictures.tray.len(), TRAY_MAX);
    assert!(develop_all(&mut app).is_empty());
    assert_eq!(app.chat.error.as_deref(), Some(t!("chat-image-limit")));
}

#[test]
fn a_paste_after_enter_does_not_leave_with_what_waits() {
    let mut app = chat_open();
    pick(&mut app, encoded(1));
    assert!(enter(&mut app).is_empty());
    pasting(&mut app);
    app.update(read("later", false));
    assert!(develop_all(&mut app).is_empty());
    let mut app = chat_open();
    write(&mut app, "first");
    let first = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(first, Err("no".into())));
    pick(&mut app, encoded(1));
    assert!(enter(&mut app).is_empty());
    tell(&mut app, PictureMsg::Discard(first));
    assert_eq!(app.chat.draft.text().trim(), "first");
    assert!(develop_all(&mut app).is_empty(), "its text came back later");
}

#[test]
fn an_image_pasted_before_returning_to_the_game_does_not_take_the_keys() {
    let mut app = chat_open();
    let ticket = pasting(&mut app);
    app.update(Message::Chat(Msg::Escape));
    let image = PictureMsg::Pasted(ticket, encoded(1));
    let effects = app.update(Message::Chat(Msg::Picture(image)));
    assert!(matches!(effects.as_slice(), [Effect::Picture(_)]));
    assert!(!app.chat.composing);
    app.update(Message::Chat(Msg::Close));
    let ticket = pasting(&mut app);
    tell(&mut app, PictureMsg::Pasted(ticket, encoded(1)));
    assert!(!app.chat.open);
    assert_eq!(app.chat.pictures.tray.len(), 2, "they wait there");
}

#[test]
fn the_forms_of_one_picture_are_one_image_and_several_files_are_several() {
    let raw = Offered::Rgba {
        width: 1,
        height: 1,
        data: vec![0; 4],
    };
    let file = |name: &str| Offered::File(name.into());
    let mut app = chat_open();
    let ticket = pasting(&mut app);
    let forms = [encoded(1), vec![raw]].concat();
    tell(&mut app, PictureMsg::Pasted(ticket, forms));
    assert_eq!(app.chat.pictures.tray.len(), 1);
    let files = [vec![file("a.png"), file("b.png")], encoded(1)].concat();
    let asked = tell(&mut app, PictureMsg::Drag(DropEvent::Dropped(files)));
    assert!(matches!(asked.as_slice(), [PictureJob::Prepare(sources)] if sources.len() == 2));
}
