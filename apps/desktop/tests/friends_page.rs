use std::time::Instant;

use coroom_desktop::ui::app::{App, Dialog, Effect, Event, Message};
use coroom_desktop::ui::screens::friends::Msg;
use coroom_desktop::ui::settings::Settings;
use coroom_desktop::ui::system::SystemAppearance;
use coroom_ui::font::Fonts;
use coroom_ui::theme::Tone;

fn app() -> App {
    App::new(
        Settings::default(),
        SystemAppearance::default(),
        Fonts::default(),
        Instant::now(),
    )
}

#[test]
fn adding_friends_validates_and_reloads() {
    let mut app = app();
    app.update(Message::Friends(Msg::ToggleAdd));
    assert!(app.friends_page.adding);
    assert!(app.update(Message::Friends(Msg::Add)).is_empty());
    assert!(app.friends_page.add_error.is_some());
    app.update(Message::Friends(Msg::AddName(" bea ".into())));
    assert_eq!(
        app.update(Message::Friends(Msg::Add)),
        [Effect::AddFriend("bea".into())]
    );
    assert!(app.friends_page.busy);
    let effects = app.update(Message::Event(Event::FriendChanged(Ok(
        "Request sent to bea".into(),
    ))));
    assert_eq!(effects, [Effect::LoadFriends]);
    assert!(!app.friends_page.busy && app.friends_page.add_name.is_empty());
    assert!(!app.friends_page.adding, "the field folds");
    assert_eq!(app.toasts.len(), 1);
    app.update(Message::Friends(Msg::ToggleAdd));
    app.update(Message::Event(Event::FriendChanged(Err(
        "no user named carla".into(),
    ))));
    assert!(app.friends_page.add_error.is_some());
    assert_eq!(app.toasts.len(), 1);
}

#[test]
fn errors_with_the_field_folded_go_to_a_toast() {
    let mut app = app();
    app.update(Message::Friends(Msg::Accept(4)));
    app.update(Message::Event(Event::FriendChanged(Err(
        "the request no longer exists".into(),
    ))));
    assert_eq!(app.toasts.len(), 1);
    assert_eq!(app.toasts[0].tone, Tone::Error);
    app.update(Message::Friends(Msg::ToggleAdd));
    assert_eq!(app.friends_page.add_error, None);
    app.update(Message::Friends(Msg::AddName("bea".into())));
    app.update(Message::Friends(Msg::ToggleAdd));
    assert!(!app.friends_page.adding && app.friends_page.add_name.is_empty());
}

#[test]
fn removing_asks_first() {
    let mut app = app();
    let effects = app.update(Message::Friends(Msg::Remove {
        user: 9,
        name: "Bea".into(),
    }));
    assert!(effects.is_empty());
    assert!(matches!(
        app.dialog,
        Some(Dialog::RemoveFriend { user: 9, .. })
    ));
    assert_eq!(
        app.update(Message::ConfirmDialog),
        [Effect::RemoveFriend(9)]
    );
    assert_eq!(app.dialog, None);
}
