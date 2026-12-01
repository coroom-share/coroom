use coroom_ui::Theme;
use coroom_ui::font::Fonts;
use coroom_ui::theme::{Accent, Mode};
use coroom_ui::widget as ui;

mod figures;
mod gallery;
mod icons;
mod pixels;
mod seat_pixels;
mod seat_plan;
mod seat_style;
mod shadows;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Press,
    Text(String),
    Toggle(bool),
    Pick(u32),
}

#[test]
fn every_component_builds_in_both_modes_and_any_accent() {
    for mode in [Mode::Light, Mode::Dark] {
        for accent in [Accent::Blue, Accent::Orange, Accent::Slate] {
            let theme = Theme::new(mode, accent, Fonts::default());
            assert!(gallery::gallery(&theme).len() > 55);
        }
    }
    assert_eq!(ui::initials("Ana Bea"), "AB");
    assert_eq!(ui::initials("bea"), "B");
}
