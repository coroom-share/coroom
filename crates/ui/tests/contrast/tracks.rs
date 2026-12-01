use coroom_ui::Theme;
use coroom_ui::style::{ContainerClass, ProgressClass, Surface};
use coroom_ui::theme::{AA_LARGE, Rgb, Tone};
use iced_widget::{container, progress_bar};

use crate::{check, fill, flat, over, planes, videos};

fn backgrounds(theme: &Theme) -> Vec<(String, Rgb)> {
    let p = theme.palette;
    planes(&p)
        .into_iter()
        .map(|(name, plane)| (name.to_owned(), plane))
        .chain(
            Tone::ALL
                .into_iter()
                .map(|tone| (format!("{tone:?} notice"), p.tone(tone).soft)),
        )
        .collect()
}

pub fn progress(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    let classes = std::iter::once(ProgressClass::Accent).chain(Tone::ALL.map(ProgressClass::Tone));
    for class in classes {
        let style = <Theme as progress_bar::Catalog>::style(theme, &class);
        for (name, plane) in backgrounds(theme) {
            let track = fill(style.background, plane);
            let edge = if style.border.width >= 1.0 {
                flat(style.border.color, plane)
            } else {
                track
            };
            let what = format!("progress {class:?}/{name}");
            check(
                failures,
                &p,
                &format!("track of {what}"),
                edge,
                plane,
                AA_LARGE,
            );
            check(
                failures,
                &p,
                &format!("fill of {what}"),
                fill(style.bar, track),
                track,
                AA_LARGE,
            );
        }
    }
}

pub fn free_seats(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    let seat = |on| {
        <Theme as container::Catalog>::style(theme, &ContainerClass::SeatEmpty { side: 44.0, on })
            .border
            .color
    };
    for (name, plane) in planes(&p) {
        let line = flat(seat(Surface::Card), plane);
        check(
            failures,
            &p,
            &format!("free seat/{name}"),
            line,
            plane,
            AA_LARGE,
        );
    }
    for (name, video) in videos(&p) {
        let panel = over(p.overlay, p.overlay_alpha, video);
        let line = flat(seat(Surface::Overlay), panel);
        let what = format!("free seat over the video/{name}");
        check(failures, &p, &what, line, panel, AA_LARGE);
    }
}
