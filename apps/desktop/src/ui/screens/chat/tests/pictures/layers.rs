use super::*;

#[test]
fn the_viewer_takes_the_keyboard_and_escape_closes_it_first() {
    let mut app = conversation(1);
    assert!(app.chat.composing);
    let open = Message::Chat(Msg::Picture(PictureMsg::Open(id(1))));
    assert!(app.update(open).contains(&Effect::FocusChat(false)));
    assert!(!app.chat.composing);
    assert!(viewer(&app).is_some());
    app.update(Message::Shortcut(crate::ui::app::Shortcut::Escape));
    assert_eq!(viewed(&app), None);
    assert!(app.chat.open && app.dialog.is_none());
    tell(&mut app, PictureMsg::Open(id(1)));
    app.update(Message::Chat(Msg::Close));
    assert_eq!(viewed(&app), None, "it does not outlive the chat");
    app.update(Message::Chat(Msg::Open));
    tell(&mut app, PictureMsg::Open(id(1)));
    app.update(Message::Guest(guest::Msg::ShowTab(Tab::Connection)));
    assert_eq!(viewed(&app), None, "nor another tab of the panel");
}

#[test]
fn the_viewer_closes_when_something_else_takes_its_place() {
    let mut app = conversation(1);
    tell(&mut app, PictureMsg::Open(id(1)));
    app.update(Message::Navigate(Page::Home));
    assert_eq!(viewed(&app), None, "another page");
    let mut app = conversation(1);
    tell(&mut app, PictureMsg::Open(id(1)));
    app.update(Message::Chat(Msg::Open));
    assert_eq!(viewed(&app), None, "the chat shortcut");
    tell(&mut app, PictureMsg::Open(id(1)));
    let dropped = DropEvent::Dropped(encoded(1));
    tell(&mut app, PictureMsg::Drag(dropped));
    assert_eq!(viewed(&app), None, "something attached");
}

#[test]
fn going_back_does_nothing_under_the_viewer() {
    let mut app = conversation(1);
    tell(&mut app, PictureMsg::Open(id(1)));
    let before = (app.screen, app.page);
    app.update(Message::Shortcut(crate::ui::app::Shortcut::Back));
    assert_eq!((app.screen, app.page), before);
    assert_eq!(viewed(&app), Some(id(1)));
}
