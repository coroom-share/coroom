use coroom_ui::Theme;
use coroom_ui::style::{ButtonClass, ContainerClass};
use coroom_ui::theme::{AA, AA_LARGE};
use iced_widget::{button, container, toggler};

use crate::{check, fill, flat, planes};

pub fn segmented(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    let group = <Theme as container::Catalog>::style(theme, &ContainerClass::Segmented);
    let thumb = <Theme as button::Catalog>::style(
        theme,
        &ButtonClass::SegmentThumb,
        button::Status::Active,
    );
    for (name, plane) in planes(&p) {
        let track = fill(group.background.expect("group background"), plane);
        let chosen = fill(thumb.background.expect("selection fill"), track);
        assert!(thumb.border.width >= 1.0, "the selection has a fillet");
        check(
            failures,
            &p,
            &format!("fillet of the chosen segment/{name}"),
            flat(thumb.border.color, track),
            track,
            AA_LARGE,
        );
        check(
            failures,
            &p,
            &format!("text of the chosen segment/{name}"),
            flat(thumb.text_color, chosen),
            chosen,
            AA,
        );
        assert_ne!(
            chosen, track,
            "{:?} {:?}: the selection has its own fill",
            p.mode, p.accent
        );
    }
}

pub fn switch(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    let switch = |status| <Theme as toggler::Catalog>::style(theme, &(), status);
    let off = switch(toggler::Status::Active { is_toggled: false });
    let on = switch(toggler::Status::Active { is_toggled: true });
    assert_eq!(off.background_border_width, 0.0);
    for (name, plane) in planes(&p) {
        let track = fill(off.background, plane);
        check(
            failures,
            &p,
            &format!("switch off/{name}"),
            track,
            plane,
            AA_LARGE,
        );
        check(
            failures,
            &p,
            &format!("handle of the switch off/{name}"),
            fill(off.foreground, track),
            track,
            AA_LARGE,
        );
        let lit = fill(on.background, plane);
        check(
            failures,
            &p,
            &format!("handle of the switch on/{name}"),
            fill(on.foreground, lit),
            lit,
            AA_LARGE,
        );
        for is_toggled in [false, true] {
            let disabled = switch(toggler::Status::Disabled { is_toggled });
            let what = format!("disabled switch ({is_toggled})/{name}");
            assert!(
                disabled.background_border_width >= 1.0,
                "{what}: has an outline"
            );
            check(
                failures,
                &p,
                &format!("outline of {what}"),
                flat(disabled.background_border_color, plane),
                plane,
                AA_LARGE,
            );
            let inside = fill(disabled.background, plane);
            check(
                failures,
                &p,
                &format!("handle of {what}"),
                fill(disabled.foreground, inside),
                inside,
                AA_LARGE,
            );
            assert_ne!(
                inside, track,
                "{:?} {:?} {what}: not 'off'",
                p.mode, p.accent
            );
        }
    }
}
