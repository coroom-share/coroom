use coroom_ui::theme::{AA, AA_LARGE, Palette, Tone};

use crate::{check, over, videos};

pub fn controls(failures: &mut Vec<String>, p: &Palette) {
    for (name, bg) in [
        ("window", p.window),
        ("card", p.card),
        ("sidebar", p.sidebar),
        ("button", p.button),
    ] {
        check(
            failures,
            p,
            &format!("disabled/{name}"),
            p.text_disabled,
            bg,
            AA,
        );
    }
    for (name, bg) in [
        ("highlighted card", p.card_hover),
        ("button", p.button),
        ("highlighted button", p.button_hover),
        ("pressed button", p.button_pressed),
        ("selected", p.selected),
    ] {
        check(failures, p, &format!("text/{name}"), p.text, bg, AA);
    }
    for (what, fg, bg) in [
        ("on accent", p.on_accent, p.accent_bg),
        ("on highlighted accent", p.on_accent, p.accent_bg_hover),
        ("destructive", p.on_destructive, p.destructive_bg),
        (
            "highlighted destructive",
            p.on_destructive,
            p.destructive_bg_hover,
        ),
    ] {
        check(failures, p, what, fg, bg, AA);
    }
    for tone in Tone::ALL {
        let colors = p.tone(tone);
        check(
            failures,
            p,
            &format!("notice {tone:?}"),
            colors.on_soft,
            colors.soft,
            AA,
        );
    }
}

pub fn overlays(failures: &mut Vec<String>, p: &Palette) {
    for (name, video) in videos(p) {
        let bg = over(p.overlay, p.overlay_alpha, video);
        check(failures, p, &format!("bar/{name}"), p.overlay_text, bg, AA);
        check(
            failures,
            p,
            &format!("bar secondary/{name}"),
            p.overlay_text_secondary,
            bg,
            AA,
        );
    }
    let toast = over(p.overlay, 0.96, p.window);
    check(failures, p, "toast", p.overlay_text, toast, AA);
}

pub fn graphics(failures: &mut Vec<String>, p: &Palette) {
    for (name, bg) in [
        ("window", p.window),
        ("card", p.card),
        ("rail", p.sidebar),
        ("dialog", p.dialog),
        ("accent fill", p.highlight),
    ] {
        check(failures, p, &format!("focus/{name}"), p.focus, bg, AA_LARGE);
    }
    check(failures, p, "error border", p.error.solid, p.card, AA_LARGE);
    for tone in Tone::ALL {
        check(
            failures,
            p,
            &format!("lamp {tone:?}"),
            p.tone(tone).solid,
            p.card,
            AA_LARGE,
        );
    }
    for name in [
        "Ana", "Bea", "Carla", "Dani", "Eva", "Fran", "Gema", "Hugo", "Irene",
    ] {
        let (bg, fg) = p.avatar(name);
        check(failures, p, &format!("seat {name}"), fg, bg, AA);
    }
}
