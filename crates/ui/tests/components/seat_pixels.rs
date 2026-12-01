use coroom_ui::Theme;
use coroom_ui::avatar::{self, AvatarImage};
use coroom_ui::font::Fonts;
use coroom_ui::style::{ContainerClass, Surface, image_radius, seat_radius};
use coroom_ui::theme::{Accent, Mode};
use coroom_ui::tokens::seat;
use coroom_ui::widget as ui;
use iced_widget::container::Catalog as _;

use crate::pixels::{cut_corners, filled_mask, headless, mask, paint};

#[test]
fn a_seat_with_a_photo_has_the_same_outline_as_one_with_initials() {
    let wanted = seat_radius(64.0);
    let given = image_radius(wanted);
    assert_eq!(
        (given.top_left, given.top_right),
        (wanted.bottom_right, wanted.bottom_left)
    );
    assert_eq!(
        (given.bottom_right, given.bottom_left),
        (wanted.top_left, wanted.top_right)
    );
    assert_eq!(image_radius(given), wanted);

    let Some(mut renderer) = headless() else {
        return;
    };
    const SIDE: u32 = 64;
    let side = SIDE as usize;
    let corner = (seat::BACK * SIDE as f32).ceil() as usize;
    let level = |side: u32| {
        let pixels = [200u8, 60, 60, 255].repeat((side * side) as usize);
        (side, pixels)
    };
    let picture = AvatarImage::from_rgba_levels(vec![level(128), level(64)]).expect("picture");
    let fill_at = (side / 10, side / 2);
    for mode in [Mode::Light, Mode::Dark] {
        let theme = Theme::new(mode, Accent::Blue, Fonts::default());
        let mut filled =
            |element| filled_mask(&paint(&mut renderer, &theme, element, SIDE), side, fill_at);
        let initials = filled(ui::avatar(&theme, "Ana", SIDE as f32));
        let photo = filled(avatar::avatar_with(
            &theme,
            "Ana",
            Some(&picture),
            SIDE as f32,
        ));
        for (what, seat_mask) in [("initials", &initials), ("photo", &photo)] {
            let [top_left, top_right, bottom_right, bottom_left] =
                cut_corners(seat_mask, side, corner);
            assert!(
                seat_mask[side * side / 2 + side / 2],
                "{mode:?} {what}: the seat is drawn"
            );
            assert!(
                top_left > 3 * bottom_left && top_right > 3 * bottom_right,
                "{mode:?} {what}: top {top_left} and {top_right}, bottom {bottom_left} and \
                 {bottom_right} pixels cut"
            );
            assert!(bottom_left > 0 && bottom_right > 0, "{mode:?} {what}");
            assert!(
                top_left.abs_diff(top_right) <= 4 && bottom_left.abs_diff(bottom_right) <= 4,
                "{mode:?} {what}: symmetric"
            );
        }
        let (a, b) = (
            cut_corners(&initials, side, corner),
            cut_corners(&photo, side, corner),
        );
        for (index, (a, b)) in a.iter().zip(b).enumerate() {
            assert!(
                a.abs_diff(b) <= 24 + a / 8,
                "{mode:?}: corner {index}: initials {a}, photo {b}"
            );
        }
        let middle = side / 4..side - side / 4;
        let different = (0..side * side)
            .filter(|index| !(middle.contains(&(index % side)) && middle.contains(&(index / side))))
            .filter(|index| initials[*index] != photo[*index])
            .count();
        assert!(
            different <= side * side / 24,
            "{mode:?}: {different} outline pixels differ"
        );
    }
}

#[test]
fn a_vacant_seat_is_an_outline_with_nothing_inside() {
    let theme = Theme::new(Mode::Dark, Accent::Blue, Fonts::default());
    let class = ContainerClass::SeatEmpty {
        side: 64.0,
        on: Surface::Card,
    };
    let style = theme.style(&class);
    assert_eq!(style.background, None);
    assert_eq!(style.border.radius, seat_radius(64.0));

    let Some(mut renderer) = headless() else {
        return;
    };
    const SIDE: u32 = 64;
    let side = SIDE as usize;
    let corner = (seat::BACK * SIDE as f32).ceil() as usize;
    for mode in [Mode::Light, Mode::Dark] {
        let theme = Theme::new(mode, Accent::Blue, Fonts::default());
        let vacant = mask(&paint(
            &mut renderer,
            &theme,
            ui::vacant_seat(SIDE as f32, Surface::Window),
            SIDE,
        ));
        let row = side / 2;
        assert!(
            (0..3).any(|x| vacant[row * side + x])
                && (0..3).any(|x| vacant[row * side + side - 1 - x]),
            "{mode:?}: the outline shows"
        );
        let inset = 4;
        let inside = (inset..side - inset)
            .flat_map(|y| (inset..side - inset).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let in_corner =
                    (*x < corner || *x >= side - corner) && (*y < corner || *y >= side - corner);
                !in_corner && vacant[y * side + x]
            })
            .count();
        assert_eq!(inside, 0, "{mode:?}: the vacant seat is empty");
        let taken = mask(&paint(
            &mut renderer,
            &theme,
            ui::avatar(&theme, "Ana", SIDE as f32),
            SIDE,
        ));
        let left_edge = |mask: &[bool], y: usize| (0..side).find(|x| mask[y * side + x]);
        for y in 0..side {
            match (left_edge(&vacant, y), left_edge(&taken, y)) {
                (Some(a), Some(b)) => {
                    assert!(a.abs_diff(b) <= 1, "{mode:?}: row {y}: {a} and {b}");
                }
                (a, b) => assert!(
                    y < 2 || y >= side - 2,
                    "{mode:?}: row {y}: vacant {a:?}, taken {b:?}"
                ),
            }
        }
    }
}
