use coroom_ui::Theme;
use coroom_ui::avatar;
use coroom_ui::font::Fonts;
use coroom_ui::style::{ContainerClass, Surface, seat_radius};
use coroom_ui::theme::{Accent, Mode, Tone};
use coroom_ui::tokens::seat;
use iced_widget::container::Catalog as _;

#[test]
fn the_seat_has_a_rounded_back_and_a_nearly_straight_base() {
    for mode in [Mode::Light, Mode::Dark] {
        let theme = Theme::new(mode, Accent::Blue, Fonts::default());
        for side in [22.0_f32, 36.0, 44.0, 72.0] {
            let (background, text) = theme.palette.avatar("Ana");
            let taken = theme.style(&ContainerClass::Seat {
                background,
                text,
                side,
            });
            let radius = taken.border.radius;
            assert_eq!(radius, seat_radius(side));
            assert!((radius.top_left - 0.42 * side).abs() < 1e-3, "{side}");
            assert!((radius.top_right - 0.42 * side).abs() < 1e-3, "{side}");
            assert!((radius.bottom_left - 0.18 * side).abs() < 1e-3, "{side}");
            assert!((radius.bottom_right - 0.18 * side).abs() < 1e-3, "{side}");
            assert!(radius.top_left < side / 2.0, "not a circle");
            assert_eq!(
                taken.background,
                Some(iced_core::Background::Color(background.color()))
            );
            assert_eq!(taken.text_color, Some(text.color()));
            assert_eq!(taken.border.width, 0.0);
            assert_eq!(taken.shadow, iced_core::Shadow::default());

            for on in [Surface::Card, Surface::Overlay] {
                let free = theme.style(&ContainerClass::SeatEmpty { side, on });
                assert_eq!(free.border.radius, radius, "the free seat, same outline");
                assert_eq!(free.background, None, "the free seat has no fill");
                assert_eq!(free.border.width, seat::OUTLINE);
                assert!(free.border.color.a > 0.0);
            }

            let ring = theme.style(&ContainerClass::SeatRing {
                tone: Tone::Success,
                side,
                gap: avatar::RING_PADDING,
            });
            assert_eq!(ring.background, None);
            assert_eq!(
                ring.border.radius.top_left,
                radius.top_left + avatar::RING_PADDING
            );
            assert_eq!(
                ring.border.radius.bottom_left,
                radius.bottom_left + avatar::RING_PADDING
            );
            assert_eq!(ring.border.color, theme.palette.success.solid.color());
        }
        for (on, plane) in [
            (Surface::Card, theme.palette.card),
            (Surface::Sidebar, theme.palette.sidebar),
            (Surface::Window, theme.palette.window),
            (Surface::Dialog, theme.palette.dialog),
            (Surface::Overlay, theme.palette.overlay),
        ] {
            let lamp = theme.style(&ContainerClass::SeatLamp {
                tone: Tone::Warning,
                on,
            });
            assert_eq!(
                lamp.background,
                Some(iced_core::Background::Color(
                    theme.palette.warning.solid.color()
                ))
            );
            assert_eq!(lamp.border.color, plane.color(), "{on:?}");
            assert_eq!(lamp.border.width, seat::LAMP_GAP);
        }
    }
}
