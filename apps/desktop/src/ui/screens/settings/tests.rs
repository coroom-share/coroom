use super::*;
use crate::ui::app::tests::app;

fn open(page: SettingsPage) -> App {
    let mut app = app();
    app.screen = Screen::Main;
    app.page = Page::Settings;
    app.settings_page.page = page;
    app
}

fn in_a_room(app: &mut App) {
    app.guest = Some(crate::ui::screens::guest::State::new(
        "K7Q2MZ".to_owned(),
        crate::ui::video::VideoFeed::detached(),
        app.now,
    ));
}

mod layout;
mod mic;
mod pages;
mod saving;
mod tones;
