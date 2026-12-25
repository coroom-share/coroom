use coroom_ui::Theme;
use coroom_ui::style::{ButtonClass, ContainerClass};
use coroom_ui::theme::{AA, AA_LARGE, Mode, Palette};
use iced_widget::{button, container};

use crate::{check, fill, flat, videos};

pub fn over_pictures(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    let night = Palette::new(Mode::Dark, p.accent);
    for status in [button::Status::Active, button::Status::Hovered] {
        let class = ButtonClass::OverlayDisc;
        let style = <Theme as button::Catalog>::style(theme, &class, status);
        for (name, picture) in videos(&p) {
            let disc = style.background.map_or(picture, |disc| fill(disc, picture));
            let what = format!("cross of the disc over an image {status:?}/{name}");
            let glyph = flat(style.text_color, disc);
            check(failures, &p, &what, glyph, disc, AA_LARGE);
            if status == button::Status::Active {
                let what = format!("progress of the disc over an image/{name}");
                check(failures, &p, &what, night.accent_text, disc, AA_LARGE);
            }
        }
    }
    let class = ContainerClass::DropTarget;
    let style = <Theme as container::Catalog>::style(theme, &class);
    let room = (p.mode == Mode::Dark).then_some(("room panel", p.overlay));
    for (name, plane) in std::iter::once(("card", p.card)).chain(room) {
        let target = style.background.map_or(plane, |target| fill(target, plane));
        let what = format!("drop target/{name}");
        let text = style.text_color.map(|text| flat(text, target));
        check(failures, &p, &what, text.unwrap_or(p.text), target, AA);
        let what = format!("icon of the drop target/{name}");
        check(failures, &p, &what, p.accent_text, target, AA_LARGE);
    }
}
