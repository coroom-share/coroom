use coroom_session::input::gamepad::{PadChoice, PadKey, SeenPad};

use crate::ui::app::{App, Effect, Message, Page};
use crate::ui::screens::settings::{self, SettingsPage};

mod describe;
mod reader;
pub(crate) mod shots;
mod view;

pub use describe::{Line, Seen, describe};
pub use reader::{Reader, Room};
pub use view::section;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snapshot {
    pub seen: Vec<SeenPad>,
    pub unreadable: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Seen(Option<Snapshot>),
    DetectAgain,
    Use(PadKey),
    Explain,
}

pub fn update(app: &mut App, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::Seen(snapshot) => {
            app.controllers = snapshot;
            Vec::new()
        }
        Msg::DetectAgain => vec![Effect::RescanControllers],
        Msg::Explain => {
            let mut effects = app.update(Message::Navigate(Page::Settings));
            effects.extend(settings::update(
                app,
                settings::Msg::Page(SettingsPage::Gamepads),
            ));
            effects
        }
        Msg::Use(key) => {
            let choice = PadChoice::Pad(key);
            app.settings.input.pad = choice.clone();
            vec![Effect::SetPadChoice(choice), Effect::SaveSettings]
        }
    }
}

pub fn wanted(app: &App) -> bool {
    app.page == Page::Settings && app.settings_page.page == SettingsPage::Gamepads
}

#[cfg(test)]
mod tests;
