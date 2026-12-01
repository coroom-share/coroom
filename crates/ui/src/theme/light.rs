use super::palette::{Night, OVERLAY_ALPHA};
use super::{
    AA, AA_LARGE, Accent, BLACK, DAY_BORDER, DAY_BORDER_STRONG, DAY_BUTTON, DAY_BUTTON_HOVER,
    DAY_BUTTON_PRESSED, DAY_DESTRUCTIVE_HOVER, DAY_ERROR, DAY_LIVE, DAY_NEUTRAL, DAY_OUTLINE,
    DAY_SIDEBAR, DAY_SUCCESS, DAY_TEXT, DAY_WARNING, DAY_WINDOW, DESTRUCTIVE, LIGHT_TEXT, Mode,
    Palette, Rgb, ToneColors, WHITE, button_background, ensure_contrast, graphic_on_all,
    readable_on_all, soft_fill,
};

pub(super) fn palette(accent: Accent) -> Palette {
    let base = accent.rgb();
    let night = Night::new(base);
    let accent_bg = button_background(base);
    let ink = ensure_contrast(base, WHITE, AA_LARGE);
    let tint = |neutral: Rgb, amount: f32| neutral.mix(ink, amount);
    let window = tint(DAY_WINDOW, 0.03);
    let sidebar = tint(DAY_SIDEBAR, 0.10);
    let card = WHITE;
    let dialog = card;
    let text = tint(DAY_TEXT, 0.04);
    let button = tint(DAY_BUTTON, 0.05);
    let selected = soft_fill(sidebar, ink, 0.16, text);
    let highlight = soft_fill(card, ink, 0.12, text);
    let (hover_alpha, pressed_alpha) = (0.07, 0.12);
    let surfaces = [window, card, sidebar, dialog];
    let grounds = [
        window,
        card,
        sidebar,
        dialog,
        selected,
        highlight,
        window.mix(text, hover_alpha),
        card.mix(text, hover_alpha),
        sidebar.mix(text, hover_alpha),
    ];
    let tone = |(solid, text): (Rgb, Rgb)| {
        let soft = solid.mix(card, 0.86);
        ToneColors {
            solid: ensure_contrast(solid, card, AA_LARGE),
            text: readable_on_all(text, &grounds),
            soft,
            on_soft: ensure_contrast(text, soft, AA),
        }
    };
    let secondary = text.mix(window, 0.30);
    Palette {
        mode: Mode::Light,
        accent,
        window,
        sidebar,
        card,
        card_hover: tint(card, 0.05),
        dialog,
        text,
        text_secondary: readable_on_all(secondary, &grounds),
        text_disabled: readable_on_all(
            text.mix(window, 0.42),
            &[window, card, sidebar, dialog, button],
        ),
        border: tint(DAY_BORDER, 0.06),
        border_strong: tint(DAY_BORDER_STRONG, 0.10),
        outline: graphic_on_all(tint(DAY_OUTLINE, 0.10), &surfaces),
        placeholder: ensure_contrast(text.mix(card, 0.52), card, AA),
        focus: readable_on_all(base, &surfaces),
        button,
        button_hover: tint(DAY_BUTTON_HOVER, 0.06),
        button_pressed: tint(DAY_BUTTON_PRESSED, 0.07),
        selected,
        highlight,
        state: text,
        hover_alpha,
        pressed_alpha,
        accent_bg: accent_bg.background,
        accent_bg_hover: ensure_contrast(accent_bg.background.mix(BLACK, 0.08), accent_bg.text, AA),
        on_accent: accent_bg.text,
        accent_text: readable_on_all(base.mix(BLACK, 0.12), &grounds),
        destructive_bg: DESTRUCTIVE,
        destructive_bg_hover: DAY_DESTRUCTIVE_HOVER,
        on_destructive: WHITE,
        info: tone((base, base.mix(BLACK, 0.12))),
        success: tone(DAY_SUCCESS),
        warning: tone(DAY_WARNING),
        error: tone(DAY_ERROR),
        neutral: tone((tint(DAY_NEUTRAL, 0.08), secondary)),
        live: tone(DAY_LIVE),
        video_backdrop: BLACK,
        overlay: night.window,
        overlay_alpha: OVERLAY_ALPHA,
        overlay_text: LIGHT_TEXT,
        overlay_text_secondary: night.overlay_text_secondary(),
        scrim: night.sidebar,
        scrim_alpha: 0.36,
        shadow: night.sidebar,
        skeleton: button,
    }
}
