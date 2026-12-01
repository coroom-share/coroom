use coroom_ui::Theme;
use coroom_ui::font::Fonts;
use coroom_ui::theme::{Accent, Mode};
use coroom_ui::tokens::beak::{HALF_WIDTH, HEIGHT};
use iced_core::{Background, Length, Padding, Point};
use iced_widget::container;
use iced_widget::overlay::menu;

use super::renderer;
use super::support::{long_options, moved, press, release};

const LEFT: f32 = 40.0;
const TOP: f32 = 20.0;
const WIDTH: f32 = 200.0;

fn first_fill(pixels: &[u8], width: u32, x: u32, fill: [u8; 3]) -> Option<u32> {
    (TOP as u32..140).find(|y| {
        let at = ((y * width + x) * 4) as usize;
        pixels[at..at + 3]
            .iter()
            .zip(fill)
            .all(|(got, want)| got.abs_diff(want) <= 3)
    })
}

#[test]
fn an_open_select_points_its_beak_at_the_button() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    for mode in [Mode::Light, Mode::Dark] {
        let theme = Theme::new(mode, Accent::Blue, Fonts::default());
        let Background::Color(color) = <Theme as menu::Catalog>::style(&theme, &()).background
        else {
            panic!("the menu has no flat fill");
        };
        let [r, g, b, _] = color.into_rgba8();
        let select = coroom_ui::widget::select_fixed(long_options(), None, |o| o, WIDTH);
        let placed = container(select)
            .padding(Padding {
                top: TOP,
                left: LEFT,
                ..Padding::ZERO
            })
            .width(Length::Fill)
            .height(Length::Fill);
        let header = Point::new(LEFT + 20.0, TOP + 10.0);
        let (_, (width, _, pixels)) = renderer.interact(
            placed.into(),
            (320, 200),
            &theme,
            &[moved(header), press(header), release(header)],
        );
        let center = (LEFT + WIDTH / 2.0) as u32;
        let first = |x: u32| first_fill(&pixels, width, x, [r, g, b]).expect("the menu is open");
        let tip = first(center);
        let left = first(center - HALF_WIDTH as u32 - 4);
        let right = first(center + HALF_WIDTH as u32 + 4);
        assert_eq!(left, right, "{mode:?}: the panel top is level");
        assert!(
            left >= tip + HEIGHT as u32 - 3,
            "{mode:?}: no beak under the button: fill at {tip} in the middle, {left} at the sides"
        );
        assert!(
            tip >= (TOP + 30.0) as u32,
            "{mode:?}: the beak starts inside the button, at {tip}"
        );
    }
}
