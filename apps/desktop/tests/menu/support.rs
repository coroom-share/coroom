use coroom_desktop::ui::shots::ShotRenderer;
use coroom_ui::Theme;
use coroom_ui::font::Fonts;
use coroom_ui::theme::{Accent, Mode};
use iced_core::{Event, Point, mouse};

pub const SIZE: (u32, u32) = (320, 200);
pub const ACTIONS: [&str; 3] = ["Mute", "Kick", "Hand over host"];

pub fn theme() -> Theme {
    Theme::new(Mode::Dark, Accent::Blue, Fonts::default())
}

pub fn moved(at: Point) -> (Event, Point) {
    (Event::Mouse(mouse::Event::CursorMoved { position: at }), at)
}

pub fn press(at: Point) -> (Event, Point) {
    (
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        at,
    )
}

pub fn release(at: Point) -> (Event, Point) {
    (
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        at,
    )
}

pub fn run(renderer: &mut ShotRenderer, events: &[(Event, Point)]) -> Vec<String> {
    let menu = coroom_ui::widget::menu(
        ACTIONS.iter().map(|action| action.to_string()).collect(),
        "More",
        |action| action,
    );
    let header = Point::new(15.0, 12.0);
    let mut all = vec![moved(header), press(header), release(header)];
    all.extend_from_slice(events);
    renderer.interact(menu, SIZE, &theme(), &all).0
}

pub fn long_options() -> Vec<String> {
    (1..=30).map(|n| format!("Option {n}")).collect()
}

pub fn run_long(renderer: &mut ShotRenderer, events: &[(Event, Point)]) -> Vec<String> {
    let select = coroom_ui::widget::select_fixed(long_options(), None, |option| option, 200.0);
    let header = Point::new(15.0, 12.0);
    let mut all = vec![moved(header), press(header), release(header)];
    all.extend_from_slice(events);
    renderer.interact(select, SIZE, &theme(), &all).0
}
