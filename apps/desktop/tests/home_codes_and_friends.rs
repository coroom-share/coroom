use std::time::Instant;

use coroom_desktop::ui::app::{App, Effect, Message, Page, Screen};
use coroom_desktop::ui::screens::home::{Msg, clean_code, sorted_friends};
use coroom_desktop::ui::settings::Settings;
use coroom_desktop::ui::system::SystemAppearance;
use coroom_transport::proto::api::{Friend, Friends};
use coroom_transport::proto::signal::Activity;
use coroom_ui::font::Fonts;

fn main_app() -> App {
    let mut app = App::new(
        Settings::default(),
        SystemAppearance::default(),
        Fonts::default(),
        Instant::now(),
    );
    app.screen = Screen::Main;
    app.page = Page::Home;
    app
}

fn friend(id: u64, name: &str, online: bool) -> Friend {
    Friend {
        id,
        username: name.to_lowercase(),
        display_name: name.to_owned(),
        online,
        activity: Default::default(),
        avatar: None,
    }
}

fn hosting(id: u64, name: &str) -> Friend {
    Friend {
        activity: Activity::Hosting,
        ..friend(id, name, true)
    }
}

#[test]
fn room_codes_are_cleaned_and_validated() {
    assert_eq!(clean_code(" k7q-2mz9 "), "K7Q2MZ");
    let mut app = main_app();
    app.update(Message::Home(Msg::Code("k7q".into())));
    assert!(app.update(Message::Home(Msg::Join)).is_empty());
    assert!(
        app.home
            .code_error
            .as_deref()
            .is_some_and(|e| e.contains("6"))
    );
    app.update(Message::Home(Msg::Code("ABC10O".into())));
    assert!(app.update(Message::Home(Msg::Join)).is_empty());
    assert!(
        app.home
            .code_error
            .as_deref()
            .is_some_and(|e| e.contains("“0”"))
    );
    app.update(Message::Home(Msg::Code("k7q2mz".into())));
    assert_eq!(app.home.code_error, None);
    let effects = app.update(Message::Home(Msg::Join));
    assert!(
        effects.contains(&Effect::Join("K7Q2MZ".into())),
        "{effects:?}"
    );
    assert_eq!(app.screen, Screen::Guest);
    assert!(app.home.code.is_empty());
}

#[test]
fn friends_sort_online_first_then_by_name() {
    let friends = Friends {
        friends: vec![
            friend(5, "eli", false),
            friend(3, "Carla", true),
            friend(4, "Dani", false),
            friend(2, "bea", true),
            friend(6, "Bea", true),
        ],
        incoming: Vec::new(),
        outgoing: Vec::new(),
    };
    let order: Vec<u64> = sorted_friends(&friends).iter().map(|f| f.id).collect();
    assert_eq!(order, [2, 6, 3, 4, 5]);
}

#[test]
fn friends_with_an_open_room_sort_first_among_the_online() {
    let friends = Friends {
        friends: vec![
            friend(2, "Bea", true),
            hosting(5, "Eli"),
            Friend {
                activity: Activity::Playing,
                ..friend(1, "Ana", true)
            },
            Friend {
                activity: Activity::Hosting,
                ..friend(4, "Dani", false)
            },
            hosting(3, "Carla"),
        ],
        incoming: Vec::new(),
        outgoing: Vec::new(),
    };
    let order: Vec<u64> = sorted_friends(&friends).iter().map(|f| f.id).collect();
    assert_eq!(order, [3, 5, 1, 2, 4]);
}
