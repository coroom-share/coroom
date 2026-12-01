use super::palette::{Night, OVERLAY_ALPHA};
use super::{
    AA, AA_LARGE, Accent, BLACK, DESTRUCTIVE, LIGHT_TEXT, Mode, NIGHT_DESTRUCTIVE_HOVER,
    NIGHT_ERROR, NIGHT_LIVE, NIGHT_SUCCESS, NIGHT_WARNING, Palette, Rgb, ToneColors, WHITE,
    button_background, ensure_contrast, graphic_on_all, readable_on_all, soft_fill,
};

pub(super) fn palette(accent: Accent) -> Palette {
    let base = accent.rgb();
    let night = Night::new(base);
    let accent_bg = button_background(base);
    let ink = night.ink;
    let window = night.window;
    let sidebar = night.sidebar;
    let lit = |amount: f32| window.mix(WHITE, amount);
    let card = lit(0.06);
    let dialog = lit(0.10);
    let text = LIGHT_TEXT.mix(ink, 0.02);
    let button = lit(0.13);
    let selected = soft_fill(sidebar, ink, 0.24, text);
    let highlight = soft_fill(dialog, ink, 0.20, text);
    let (hover_alpha, pressed_alpha) = (0.08, 0.14);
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
        dialog.mix(text, hover_alpha),
    ];
    let tone = |(solid, text): (Rgb, Rgb)| {
        let soft = solid.mix(card, 0.78);
        ToneColors {
            solid: ensure_contrast(solid, card, AA_LARGE),
            text: readable_on_all(text, &grounds),
            soft,
            on_soft: ensure_contrast(text, soft, AA),
        }
    };
    let secondary = text.mix(window, 0.28);
    Palette {
        mode: Mode::Dark,
        accent,
        window,
        sidebar,
        card,
        card_hover: lit(0.10),
        dialog,
        text,
        text_secondary: readable_on_all(secondary, &grounds),
        text_disabled: readable_on_all(
            text.mix(window, 0.42),
            &[window, card, sidebar, dialog, button],
        ),
        border: lit(0.12),
        border_strong: lit(0.28),
        outline: graphic_on_all(lit(0.42), &surfaces),
        placeholder: ensure_contrast(text.mix(card, 0.50), card, AA),
        focus: readable_on_all(base.mix(WHITE, 0.25), &surfaces),
        button,
        button_hover: lit(0.17),
        button_pressed: lit(0.21),
        selected,
        highlight,
        state: text,
        hover_alpha,
        pressed_alpha,
        accent_bg: accent_bg.background,
        accent_bg_hover: ensure_contrast(accent_bg.background.mix(WHITE, 0.08), accent_bg.text, AA),
        on_accent: accent_bg.text,
        accent_text: readable_on_all(base.mix(WHITE, 0.35), &grounds),
        destructive_bg: DESTRUCTIVE,
        destructive_bg_hover: NIGHT_DESTRUCTIVE_HOVER,
        on_destructive: WHITE,
        info: tone((base, base.mix(WHITE, 0.35))),
        success: tone(NIGHT_SUCCESS),
        warning: tone(NIGHT_WARNING),
        error: tone(NIGHT_ERROR),
        neutral: tone((lit(0.48), secondary)),
        live: tone(NIGHT_LIVE),
        video_backdrop: BLACK,
        overlay: night.window,
        overlay_alpha: OVERLAY_ALPHA,
        overlay_text: LIGHT_TEXT,
        overlay_text_secondary: night.overlay_text_secondary(),
        scrim: BLACK,
        scrim_alpha: 0.55,
        shadow: BLACK,
        skeleton: button,
    }
}
