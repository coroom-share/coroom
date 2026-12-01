use coroom_ui::Theme;
use coroom_ui::style::ButtonClass;
use coroom_ui::theme::{AA, AA_LARGE};
use iced_core::Background;
use iced_widget::button;

use crate::{check, fill, flat, over, videos};

pub fn overlay_choices(failures: &mut Vec<String>, theme: &Theme) {
    let p = theme.palette;
    let primary =
        <Theme as button::Catalog>::style(theme, &ButtonClass::Primary, button::Status::Active);
    for rule in [1.0, 2.0] {
        let class = ButtonClass::OverlayChoice {
            selected: true,
            rule,
        };
        let style = <Theme as button::Catalog>::style(theme, &class, button::Status::Active);
        assert_ne!(
            style.background, primary.background,
            "{:?} {:?}: a chosen option is not filled like the primary",
            p.mode, p.accent
        );
        assert_eq!(style.border.width, rule);
        for (name, video) in videos(&p) {
            let panel = over(p.overlay, p.overlay_alpha, video);
            let chosen = style
                .background
                .map_or(panel, |background: Background| fill(background, panel));
            let what = format!("chosen option over the video ({rule} px)/{name}");
            check(
                failures,
                &p,
                &format!("rule of {what}"),
                flat(style.border.color, panel),
                panel,
                AA_LARGE,
            );
            check(
                failures,
                &p,
                &format!("text of {what}"),
                flat(style.text_color, chosen),
                chosen,
                AA,
            );
        }
    }
}
