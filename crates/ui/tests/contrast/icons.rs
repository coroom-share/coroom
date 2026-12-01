use coroom_ui::Theme;
use coroom_ui::style::ButtonClass;
use coroom_ui::theme::AA_LARGE;
use coroom_ui::widget::Kind;
use iced_widget::{button, svg};

use crate::{check, fill, flat};

const KINDS: [(Kind, ButtonClass); 7] = [
    (Kind::Primary, ButtonClass::Primary),
    (Kind::Normal, ButtonClass::Normal),
    (Kind::Flat, ButtonClass::Flat),
    (Kind::Link, ButtonClass::Link),
    (Kind::Destructive, ButtonClass::Destructive),
    (Kind::DestructiveFlat, ButtonClass::DestructiveFlat),
    (Kind::DestructiveSoft, ButtonClass::DestructiveSoft),
];

pub fn disabled_buttons(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    for (kind, class) in KINDS {
        let style = <Theme as button::Catalog>::style(theme, &class, button::Status::Disabled);
        let glyph = <Theme as svg::Catalog>::style(theme, &kind.glyph(false), svg::Status::Idle);
        let Some(color) = glyph.color else {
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
