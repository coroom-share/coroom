use coroom_ui::beak::{offset, place};
use coroom_ui::tokens::beak::{HALF_WIDTH, HEIGHT};
use coroom_ui::tokens::radius;
use iced_core::{Point, Rectangle, Vector};

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
    Rectangle {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn a_panel_below_its_button_moves_down_and_the_beak_joins_them() {
    let button = rect(100.0, 20.0, 200.0, 36.0);
    let menu = rect(100.0, 56.0, 200.0, 120.0);
    let shift = offset(button, menu);
    assert_eq!(shift, Vector::new(0.0, HEIGHT));
    let panel = menu + shift;
    let beak = place(button, panel, radius::CONTROL);
    assert!(beak.points_up());
    assert_eq!(beak.tip, Point::new(button.center_x(), 56.0));
    assert_eq!(beak.base, panel.y);
    assert_eq!(beak.half_width, HALF_WIDTH);
    let bounds = beak.bounds();
    assert!(bounds.x >= panel.x && bounds.x + bounds.width <= panel.x + panel.width);
    assert_eq!(bounds.y + bounds.height, panel.y);
}

#[test]
fn a_panel_above_its_button_moves_up_and_the_beak_points_down() {
    let button = rect(100.0, 500.0, 200.0, 36.0);
    let menu = rect(100.0, 380.0, 200.0, 120.0);
    let shift = offset(button, menu);
    assert_eq!(shift, Vector::new(0.0, -HEIGHT));
    let panel = menu + shift;
    let beak = place(button, panel, radius::CONTROL);
    assert!(!beak.points_up());
    assert_eq!(beak.tip, Point::new(button.center_x(), button.y));
    assert_eq!(beak.base, panel.y + panel.height);
}

#[test]
fn the_panel_lands_on_whole_pixels() {
    let button = rect(10.0, 10.0, 120.0, 34.2);
    let menu = rect(10.0, 44.2, 120.0, 80.0);
    let panel = menu + offset(button, menu);
    assert_eq!(panel.y, panel.y.round());
    assert!((panel.y - (44.2 + HEIGHT)).abs() < 0.5);
}

#[test]
fn the_beak_stays_clear_of_the_rounded_corners() {
    let panel = rect(100.0, 64.0, 200.0, 120.0);
    let inset = radius::CONTROL + HALF_WIDTH;
    let near_left = place(rect(90.0, 20.0, 12.0, 36.0), panel, radius::CONTROL);
    assert_eq!(near_left.tip.x, panel.x + inset);
    let near_right = place(rect(310.0, 20.0, 12.0, 36.0), panel, radius::CONTROL);
    assert_eq!(near_right.tip.x, panel.x + panel.width - inset);
    let narrow = rect(100.0, 64.0, 20.0, 40.0);
    assert_eq!(
        place(rect(0.0, 20.0, 12.0, 36.0), narrow, radius::CONTROL)
            .tip
            .x,
        narrow.center_x()
    );
}
