use coroom_ui::Theme;
use coroom_ui::style::{ButtonClass, SvgClass};
use coroom_ui::theme::{AA_LARGE, Rgb, Tone};
use coroom_ui::widget::Kind;
use iced_widget::{button, svg};

use crate::{check, fill, flat, over, videos};

const KINDS: [(Kind, ButtonClass); 7] = [
    (Kind::Primary, ButtonClass::Primary),
    (Kind::Normal, ButtonClass::Normal),
    (Kind::Flat, ButtonClass::Flat),
    (Kind::Link, ButtonClass::Link),
    (Kind::Destructive, ButtonClass::Destructive),
    (Kind::DestructiveFlat, ButtonClass::DestructiveFlat),
    (Kind::DestructiveSoft, ButtonClass::DestructiveSoft),
];

fn tint(theme: &Theme, class: SvgClass) -> Option<iced_core::Color> {
    <Theme as svg::Catalog>::style(theme, &class, svg::Status::Idle).color
}

pub fn disabled_buttons(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    for (kind, class) in KINDS {
        let style = <Theme as button::Catalog>::style(theme, &class, button::Status::Disabled);
        let Some(color) = tint(theme, kind.glyph(false)) else {
            failures.push(format!("{kind:?}: the disabled icon has no colour"));
            continue;
        };
        for (name, plane) in [("card", p.card), ("window", p.window), ("dialog", p.dialog)] {
            let under = style.background.map_or(plane, |bg| fill(bg, plane));
            check(
                failures,
                &p,
                &format!("icon of a disabled {kind:?} button/{name}"),
                flat(color, under),
                under,
                AA_LARGE,
            );
        }
    }
}

pub fn overlay_tones(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    let mut backgrounds: Vec<(String, Rgb)> = videos(&p)
        .into_iter()
        .map(|(name, video)| {
            (
                format!("panel/{name}"),
                over(p.overlay, p.overlay_alpha, video),
            )
        })
        .collect();
    backgrounds.push(("toast".to_owned(), over(p.overlay, 0.96, p.window)));
    for tone in Tone::ALL {
        let Some(color) = tint(theme, SvgClass::OverlayTone(tone)) else {
            failures.push(format!("{tone:?}: the overlay icon has no colour"));
            continue;
        };
        for (name, bg) in &backgrounds {
            check(
                failures,
                &p,
                &format!("{tone:?} icon over the video/{name}"),
                flat(color, *bg),
                *bg,
                AA_LARGE,
            );
        }
    }
}
