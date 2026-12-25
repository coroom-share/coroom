use super::*;

fn order(app: &App) -> Vec<String> {
    let text = |listed| match listed {
        Listed::Entry(Entry::Message { line, .. }) => line.text.clone(),
        Listed::Entry(Entry::System { .. }) => "system".to_owned(),
        Listed::Outgoing(_) => "image".to_owned(),
    };
    app.chat.listed(0).into_iter().map(text).collect()
}

#[test]
fn an_image_that_fails_keeps_its_place_in_the_conversation() {
    let mut app = chat_open();
    message(&mut app, line(2, "Carla", "before", false));
    let ticket = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(ticket, Err("no".into())));
    message(&mut app, line(2, "Carla", "after", false));
    assert_eq!(order(&app), ["before", "image", "after"]);
    assert_eq!(app.chat.listed(1).len(), 2);
    let messages = vec![
        line(2, "Carla", "old", false),
        line(2, "Carla", "new", false),
    ];
    let history = SessionEvent::ChatHistory { messages };
    app.update(Message::Event(Event::Guest(history)));
    assert_eq!(order(&app), ["old", "new", "image"], "it did not get there");
    message(&mut app, line(2, "Carla", "later", false));
    assert_eq!(order(&app), ["old", "new", "image", "later"]);
}

#[test]
fn what_is_on_its_way_is_listed_after_the_conversation() {
    let mut app = chat_open();
    let first = sending(&mut app);
    let second = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(first, Ok(id(7))));
    message(&mut app, line(2, "Carla", "meanwhile", false));
    assert_eq!(order(&app), ["meanwhile", "image", "image"]);
    message(&mut app, with_picture(7, true));
    assert_eq!(order(&app), ["meanwhile", "", "image"]);
    tell(&mut app, PictureMsg::Posted(second, Err("no".into())));
    message(&mut app, line(2, "Carla", "later", false));
    assert_eq!(order(&app), ["meanwhile", "", "image", "later"]);
    tell(&mut app, PictureMsg::Retry(second));
    assert_eq!(order(&app), ["meanwhile", "", "later", "image"]);
}

#[test]
fn a_refused_image_stays_after_the_ones_sent_before_it() {
    let mut app = chat_open();
    let first = sending(&mut app);
    let second = sending(&mut app);
    let refused = sending(&mut app);
    tell(&mut app, PictureMsg::Posted(refused, Err("wait".into())));
    tell(&mut app, PictureMsg::Posted(first, Ok(id(7))));
    message(&mut app, with_picture(7, true));
    assert_eq!(order(&app), ["", "image", "image"]);
    let last = match app.chat.listed(0).last() {
        Some(Listed::Outgoing(item)) => item.ticket,
        other => panic!("{other:?}"),
    };
    assert_eq!(last, refused);
    tell(&mut app, PictureMsg::Posted(second, Ok(id(8))));
    tell(&mut app, PictureMsg::Cancelled(id(8), true));
    message(&mut app, line(2, "Carla", "later", false));
    assert_eq!(order(&app), ["", "image", "later"]);
}
