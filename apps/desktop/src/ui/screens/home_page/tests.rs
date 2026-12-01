use super::*;
use crate::ui::app::tests::app;
use crate::ui::screens::host::SourceChoice;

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

fn with_friends(app: &mut App) {
    app.update(Message::Event(Event::Friends(Ok(Friends {
        friends: vec![hosting(2, "Bea"), friend(3, "Carla", true)],
        incoming: Vec::new(),
        outgoing: Vec::new(),
    }))));
    app.toasts.clear();
}

fn main_app() -> App {
    let mut app = app();
    app.screen = Screen::Main;
    app.page = Page::Home;
    app
}

fn invited(app: &mut App, user: u64, code: &str) {
    app.update(Message::Event(Event::Invited(Invitation {
        from_user: user,
        from_name: "Bea".into(),
        code: code.into(),
    })));
}

mod asks;
mod joining;
mod page;
mod tray;
