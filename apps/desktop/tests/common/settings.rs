#![allow(dead_code, unused_imports)]

pub use std::time::Duration;

pub use coroom_desktop::ui::app::{App, AudioDevice, Event, Message};
pub use coroom_desktop::ui::screens::host;
pub use coroom_desktop::ui::screens::settings::{
    Capture, Choice, Msg, NAV_ID, ROW_ID, SettingsPage, ToneOption,
};
pub use coroom_desktop::ui::settings::{
    CodecChoice, MotionChoice, NoiseQuality, QualityPreset, SoundEvent, ThemeChoice,
};
pub use coroom_desktop::ui::shots::{SIZE, ShotRenderer, scenes};
pub use coroom_ui::Renderer;
pub use iced_core::widget::Id;
pub use iced_core::widget::operation::Operation;
pub use iced_core::{Event as UiEvent, Point, Rectangle, Size, mouse};
pub use iced_runtime::user_interface::{Cache, UserInterface};

pub fn shots() -> Option<ShotRenderer> {
    match ShotRenderer::new() {
        Ok(shots) => Some(shots),
        Err(err) => {
            eprintln!("no settings test: {err}");
            None
        }
    }
}

pub fn scene(name: &str) -> App {
    let wanted = format!("{name}-light");
    scenes()
        .into_iter()
        .find(|scene| scene.name == wanted)
        .unwrap_or_else(|| panic!("no scene {wanted}"))
        .app
}

pub struct Bounds {
    prefix: &'static str,
    found: Vec<(String, Rectangle)>,
}

impl Operation for Bounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        let Some(id) = id else { return };
        let debug = format!("{id:?}");
        let (Some(start), Some(end)) = (debug.find('"'), debug.rfind('"')) else {
            return;
        };
        let name = &debug[start + 1..end];
        if let Some(name) = name.strip_prefix(self.prefix) {
            self.found.push((name.to_owned(), bounds));
        }
    }
}

pub fn measure(
    renderer: &mut Renderer,
    app: &App,
    prefix: &'static str,
) -> Vec<(String, Rectangle)> {
    let mut interface = UserInterface::build(
        app.view(),
        Size::new(SIZE.0 as f32, SIZE.1 as f32),
        Cache::new(),
        renderer,
    );
    let mut bounds = Bounds {
        prefix,
        found: Vec::new(),
    };
    interface.operate(renderer, &mut bounds);
    bounds.found
}

pub fn click(at: Point) -> [(UiEvent, Point); 3] {
    [
        (
            UiEvent::Mouse(mouse::Event::CursorMoved { position: at }),
            at,
        ),
        (
            UiEvent::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            at,
        ),
        (
            UiEvent::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            at,
        ),
    ]
}

pub fn expected_row(page: SettingsPage) -> &'static str {
    match page {
        SettingsPage::Help => "Screen capture works",
        SettingsPage::Network => "Relay usage this month",
        SettingsPage::Audio => "Game volume",
        SettingsPage::Video => "Default quality",
        SettingsPage::Room => "Guests join muted",
        SettingsPage::Notifications => "Interface sounds",
        SettingsPage::Gamepads => "Controller you send",
        SettingsPage::Shortcuts => "Push to talk",
        SettingsPage::Appearance => "Animations",
        SettingsPage::About => "Check for new versions",
    }
}

pub fn pick<T>(value: T, label: &str) -> Choice<T> {
    Choice {
        value,
        label: label.to_owned(),
    }
}

pub type Change = Box<dyn Fn(&mut App)>;

pub fn steady(shots: &mut ShotRenderer, name: &str, changes: Vec<(&str, Change)>) {
    let mut app = scene(name);
    let before = measure(shots.renderer(), &app, ROW_ID);
    assert!(!before.is_empty(), "{name}: no rows");
    for (what, change) in changes {
        change(&mut app);
        let after = measure(shots.renderer(), &app, ROW_ID);
        assert_eq!(
            after.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            before.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            "{name}, {what}: the same rows"
        );
        for ((row, was), (_, now)) in before.iter().zip(&after) {
            assert_eq!(was, now, "{name}, {what}: {row:?} moves or changes height");
        }
    }
}

pub fn settings(msg: Msg) -> Change {
    Box::new(move |app| {
        app.update(Message::Settings(msg.clone()));
    })
}

pub fn noise(quality: NoiseQuality) -> Change {
    settings(Msg::NoiseQuality(pick(quality, "")))
}

pub fn video(msg: host::Msg) -> Change {
    Box::new(move |app| {
        app.update(Message::Host(msg.clone()));
    })
}
