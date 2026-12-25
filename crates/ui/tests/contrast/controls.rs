use coroom_ui::Theme;
use coroom_ui::font::Fonts;
use coroom_ui::style::SliderClass;
use coroom_ui::theme::{AA_LARGE, Mode};
use iced_widget::slider;

use crate::{
    accents, check, choices, fields, fill, icons, over, pictures, planes, switches, tracks, videos,
};

fn sliders(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    for class in [SliderClass::Accent, SliderClass::AccentMuted] {
        for status in [
            slider::Status::Active,
            slider::Status::Hovered,
            slider::Status::Dragged,
        ] {
            let style = <Theme as slider::Catalog>::style(theme, &class, status);
            for (name, plane) in planes(&p) {
                let what = format!("slider {class:?} {status:?}/{name}");
                check(
                    failures,
                    &p,
                    &format!("handle of {what}"),
                    fill(style.handle.background, plane),
                    plane,
                    AA_LARGE,
                );
                check(
                    failures,
                    &p,
                    &format!("empty rail of {what}"),
                    fill(style.rail.backgrounds.1, plane),
                    plane,
                    AA_LARGE,
                );
            }
            assert_ne!(
                style.rail.backgrounds.0, style.rail.backgrounds.1,
                "{:?} {:?} {class:?}: the travelled part differs from the rest",
                p.mode, p.accent
            );
        }
    }
    for class in [SliderClass::Overlay, SliderClass::OverlayMuted] {
        let style = <Theme as slider::Catalog>::style(theme, &class, slider::Status::Active);
        for (name, video) in videos(&p) {
            let panel = over(p.overlay, p.overlay_alpha, video);
            let what = format!("slider {class:?}/{name}");
            check(
                failures,
                &p,
                &format!("handle of {what}"),
                fill(style.handle.background, panel),
                panel,
                AA_LARGE,
            );
            check(
                failures,
                &p,
                &format!("empty rail of {what}"),
                fill(style.rail.backgrounds.1, panel),
                panel,
                AA_LARGE,
            );
        }
    }
}

#[test]
fn controls_show_on_their_planes_with_any_accent() {
    let mut failures = Vec::new();
    for accent in accents() {
        for mode in [Mode::Light, Mode::Dark] {
            let theme = Theme::new(mode, accent, Fonts::default());
            sliders(&mut failures, &theme);
            switches::segmented(&mut failures, &theme);
            switches::switch(&mut failures, &theme);
            fields::placeholders(&mut failures, &theme);
            fields::borders(&mut failures, &theme);
            fields::editors(&mut failures, &theme);
            fields::outline(&mut failures, &theme);
            icons::disabled_buttons(&mut failures, &theme);
            icons::overlay_tones(&mut failures, &theme);
            tracks::progress(&mut failures, &theme);
            tracks::free_seats(&mut failures, &theme);
            choices::overlay_choices(&mut failures, &theme);
            pictures::over_pictures(&mut failures, &theme);
        }
    }
    assert!(
        failures.is_empty(),
        "{} controls that do not show:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
