use coroom_ui::Theme;
use coroom_ui::font::Fonts;
use coroom_ui::style::{ButtonClass, ContainerClass};
use coroom_ui::theme::{Accent, Mode};
use coroom_ui::tokens::sign;
use iced_widget::container::Catalog as _;

#[test]
fn only_what_floats_casts_a_shadow() {
    for mode in [Mode::Light, Mode::Dark] {
        let theme = Theme::new(mode, Accent::Blue, Fonts::default());
        for class in [
            ContainerClass::Card,
            ContainerClass::CardAccent,
            ContainerClass::Ticket,
            ContainerClass::CodeCell {
                radius: sign::LARGE.radius,
            },
            ContainerClass::Sidebar,
            ContainerClass::Window,
            ContainerClass::CardLive {
                live: 1.0,
                glow: 0.0,
            },
        ] {
            let style = theme.style(&class);
            assert_eq!(style.shadow.color.a, 0.0, "{mode:?} {class:?}: no shadow");
            assert!(style.background.is_some(), "{mode:?} {class:?}");
        }
        for class in [ContainerClass::Card, ContainerClass::Ticket] {
            let style = theme.style(&class);
            assert_eq!(style.border.width, 1.0, "{class:?}: thin fillet");
            assert_eq!(style.border.color, theme.palette.border.color());
        }
        for class in [ContainerClass::Dialog, ContainerClass::Toast] {
            let shadow = theme.style(&class).shadow;
            assert!(shadow.color.a > 0.0, "{mode:?} {class:?}: floats");
            assert!(shadow.offset.y > 0.0, "{mode:?} {class:?}: offset");
            assert!(shadow.blur_radius > 0.0, "{mode:?} {class:?}: blurred");
        }
    }
}

#[test]
fn the_chosen_destination_is_a_soft_accent_fill() {
    use iced_widget::button::{Catalog, Status};
    let style_of = |theme: &Theme, class: ButtonClass, status: Status| {
        <Theme as Catalog>::style(theme, &class, status)
    };
    for mode in [Mode::Light, Mode::Dark] {
        let theme = Theme::new(mode, Accent::Blue, Fonts::default());
        let chosen = style_of(&theme, ButtonClass::Nav { selected: true }, Status::Active);
        assert_eq!(
            chosen.background,
            Some(iced_core::Background::Color(theme.palette.selected.color()))
        );
        assert_eq!(chosen.border.width, 0.0, "no stripe and no border");
        assert_eq!(chosen.text_color, theme.palette.text.color());
        let other = style_of(&theme, ButtonClass::Nav { selected: false }, Status::Active);
        assert_eq!(other.background, None);
        let hovered = style_of(
            &theme,
            ButtonClass::Nav { selected: false },
            Status::Hovered,
        );
        assert_eq!(
            hovered.background,
            Some(iced_core::Background::Color(
                theme.palette.state.alpha(theme.palette.hover_alpha)
            ))
        );
        for class in [
            ButtonClass::Card,
            ButtonClass::Choice { selected: true },
            ButtonClass::ChoiceLit { lit: 1.0 },
            ButtonClass::SegmentThumb,
            ButtonClass::Nav { selected: true },
        ] {
            for status in [Status::Active, Status::Hovered, Status::Pressed] {
                let style = style_of(&theme, class, status);
                assert_eq!(style.shadow.color.a, 0.0, "{mode:?} {class:?} {status:?}");
            }
        }
    }
}
