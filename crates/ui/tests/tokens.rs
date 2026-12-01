use coroom_ui::tokens::{motion, radius, seat, sign, size, space, text};

#[test]
fn spacing_is_the_four_point_scale() {
    assert_eq!(space::SCALE, [4.0, 8.0, 12.0, 16.0, 24.0, 32.0]);
    assert!(space::SCALE.iter().all(|step| step % 4.0 == 0.0));
    assert!(space::SCALE.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn radii_and_type_follow_the_contract() {
    assert_eq!(
        (radius::CONTROL, radius::CARD, radius::DIALOG),
        (8.0, 12.0, 16.0)
    );
    assert_eq!((radius::PILL, radius::CELL), (999.0, 6.0));
    assert_eq!(
        (text::TITLE, text::HEADING, text::BODY, text::SECONDARY),
        (26.0, 18.0, 14.0, 13.0)
    );
}

#[test]
fn the_seat_keeps_its_proportions_at_any_side() {
    assert_eq!((seat::BACK, seat::BASE), (0.42, 0.18));
    for side in [20.0_f32, 22.0, 32.0, 36.0, 44.0, 72.0, 96.0] {
        let (back, base) = seat::radii(side);
        assert!((back / side - 0.42).abs() < 1e-6, "{side}");
        assert!((base / side - 0.18).abs() < 1e-6, "{side}");
        assert!(back > 2.0 * base && back < side / 2.0, "{side}");
        let lamp = seat::lamp(side) + 2.0 * seat::LAMP_GAP;
        assert!(seat::lamp(side) >= seat::LAMP_MIN, "{side}");
        assert!(lamp <= side * 0.62, "{side}: {lamp}");
    }
    assert_eq!(
        (seat::ROW, seat::ROW_SMALL, seat::LABEL),
        (44.0, 32.0, 68.0)
    );
    assert_eq!(seat::ROW_MIN, 4);
}

#[test]
fn sign_cells_come_in_two_sizes_grouped_by_three() {
    assert_eq!(sign::GROUP, 3);
    for cell in [sign::LARGE, sign::SMALL] {
        assert!(cell.width < cell.height, "cells taller than wide");
        assert!(cell.text < cell.height && cell.text <= cell.width);
        assert!(
            cell.group_gap >= 3.0 * cell.gap,
            "the gap between groups stands out from the gap between cells"
        );
        assert_eq!(cell.gap % 2.0, 0.0);
    }
    assert_eq!(sign::LARGE.width, 2.0 * sign::SMALL.width);
    assert_eq!(sign::LARGE.height, 2.0 * sign::SMALL.height);
    let six = 6.0 * sign::LARGE.width + 4.0 * sign::LARGE.gap + sign::LARGE.group_gap;
    assert!(six <= size::NARROW - 2.0 * space::L, "{six}");
}

#[test]
fn motion_follows_the_contract() {
    let entries = [
        motion::HOVER,
        motion::QUICK,
        motion::PANEL,
        motion::SCREEN,
        motion::MOMENT,
    ];
    assert_eq!(
        entries.map(|duration| duration.as_millis()),
        [90, 140, 200, 260, 420]
    );
    assert!(entries.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(motion::PRESS < motion::HOVER);
    assert_eq!(motion::EXIT_PERCENT, 70);
    assert_eq!(
        (
            motion::STAGGER.as_millis(),
            motion::STAGGER_MENU.as_millis()
        ),
        (30, 15)
    );
    assert_eq!((motion::SLIDE, motion::PRESS_SCALE), (36.0, 0.96));
    assert_eq!(
        (motion::TOAST.as_millis(), motion::BAR_HIDE.as_millis()),
        (4_000, 2_500)
    );
}
