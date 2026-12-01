use coroom_ui::avatar::{
    AvatarImage, RING_PADDING, SPEAKER_AVATAR, SeatRow, seat_plan, speaker_rows,
};
use coroom_ui::style::{seat_radius, seat_ring_radius};
use coroom_ui::theme::{Accent, Mode, Palette};
use coroom_ui::tokens::seat;

#[test]
fn rows_fit_everyone_or_end_with_how_many_more() {
    assert_eq!(speaker_rows(0, 4), (0, 0));
    assert_eq!(speaker_rows(1, 4), (1, 0));
    assert_eq!(speaker_rows(3, 4), (3, 0), "three people, three rows");
    assert_eq!(speaker_rows(4, 4), (4, 0));
    assert_eq!(
        speaker_rows(5, 4),
        (3, 2),
        "the fourth row says 'and 2 more'"
    );
    assert_eq!(speaker_rows(40, 4), (3, 37));
}

#[test]
fn initials_keep_their_colour_per_name_and_names_spread_over_the_colours() {
    let palette = Palette::new(Mode::Light, Accent::default());
    assert_eq!(palette.avatar("Carla"), palette.avatar("Carla"));
    let names = ["Ana", "Bea", "Carla", "Dani", "Eli", "Fran", "Gael", "Hugo"];
    let colours: std::collections::HashSet<_> = names
        .iter()
        .map(|name| format!("{:?}", palette.avatar(name)))
        .collect();
    assert!(
        colours.len() >= 6,
        "eight short names, at least six colours: {}",
        colours.len()
    );
}

#[test]
fn a_row_fills_up_to_its_minimum_with_free_seats() {
    let empty = seat_plan(0, 4, usize::MAX);
    assert_eq!((empty.shown, empty.more, empty.free), (0, 0, 4));
    assert_eq!(empty.free_numbers().collect::<Vec<_>>(), [1, 2, 3, 4]);
    let host = seat_plan(1, 4, usize::MAX);
    assert_eq!((host.shown, host.more, host.free), (1, 0, 3));
    assert_eq!(host.free_numbers().collect::<Vec<_>>(), [2, 3, 4]);
    assert_eq!(host.seats(), 4);
    let three = seat_plan(3, 4, usize::MAX);
    assert_eq!(three.free_numbers().collect::<Vec<_>>(), [4]);
    for people in [4, 5, 9] {
        let plan = seat_plan(people, 4, usize::MAX);
        assert_eq!((plan.shown, plan.more, plan.free), (people, 0, 0));
        assert_eq!(plan.seats(), people);
        assert!(plan.free_numbers().is_empty());
    }
    for people in [0, 1, 2, 7] {
        let plan = seat_plan(people, 0, usize::MAX);
        assert_eq!((plan.shown, plan.more, plan.free), (people, 0, 0));
        assert_eq!(plan.seats(), people);
        assert!(plan.free_numbers().is_empty());
    }
    let capped = seat_plan(9, 0, 4);
    assert_eq!((capped.shown, capped.more, capped.free), (3, 6, 0));
    assert_eq!(SeatRow::default().min(0).min, 0);
}

#[test]
fn a_row_with_a_maximum_counts_the_rest_in_its_last_seat() {
    let fits = seat_plan(6, 4, 6);
    assert_eq!((fits.shown, fits.more, fits.free), (6, 0, 0));
    let over = seat_plan(8, 4, 6);
    assert_eq!((over.shown, over.more, over.free), (5, 3, 0));
    assert_eq!(over.seats(), 6);
    let one_over = seat_plan(7, 4, 6);
    assert_eq!((one_over.shown, one_over.more), (5, 2));
    let narrow = seat_plan(5, 6, 3);
    assert_eq!((narrow.shown, narrow.more, narrow.free), (2, 3, 3));
    assert_eq!(narrow.free_numbers().collect::<Vec<_>>(), [4, 5, 6]);
    let none = seat_plan(3, 0, 0);
    assert_eq!((none.shown, none.more), (0, 3));
    assert_eq!(none.seats(), 1);
}

#[test]
fn the_ring_follows_the_seat_at_its_distance() {
    for side in [SPEAKER_AVATAR, 36.0, 44.0, 72.0] {
        let seat = seat_radius(side);
        assert_eq!(seat.top_left, seat.top_right);
        assert_eq!(seat.bottom_left, seat.bottom_right);
        assert!((seat.top_left - side * seat::BACK).abs() < 1e-4);
        assert!((seat.bottom_left - side * seat::BASE).abs() < 1e-4);
        let ring = seat_ring_radius(side, RING_PADDING);
        assert!((ring.top_left - seat.top_left - RING_PADDING).abs() < 1e-4);
        assert!((ring.bottom_right - seat.bottom_right - RING_PADDING).abs() < 1e-4);
        assert!(ring.top_left < (side + 2.0 * RING_PADDING) / 2.0);
    }
}

#[test]
fn levels_with_the_wrong_size_are_refused() {
    assert!(AvatarImage::from_rgba_levels(Vec::new()).is_none());
    assert!(AvatarImage::from_rgba_levels(vec![(4, vec![0; 63])]).is_none());
    assert!(AvatarImage::from_rgba_levels(vec![(4, vec![0; 64])]).is_some());
}
