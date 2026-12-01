use super::{
    AA, AA_LARGE, Accent, DARK_ON_ACCENT, LIGHT_TEXT, Mode, NIGHT_SIDEBAR, NIGHT_WINDOW, Rgb,
    SEATS, Tone, ToneColors, WHITE, contrast, dark, ensure_contrast, light,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub mode: Mode,
    pub accent: Accent,
    pub window: Rgb,
    pub sidebar: Rgb,
    pub card: Rgb,
    pub card_hover: Rgb,
    pub dialog: Rgb,
    pub text: Rgb,
    pub text_secondary: Rgb,
    pub text_disabled: Rgb,
    pub border: Rgb,
    pub border_strong: Rgb,
    pub outline: Rgb,
    pub placeholder: Rgb,
    pub focus: Rgb,
    pub button: Rgb,
    pub button_hover: Rgb,
    pub button_pressed: Rgb,
    pub selected: Rgb,
    pub highlight: Rgb,
    pub state: Rgb,
    pub hover_alpha: f32,
    pub pressed_alpha: f32,
    pub accent_bg: Rgb,
    pub accent_bg_hover: Rgb,
    pub on_accent: Rgb,
    pub accent_text: Rgb,
    pub destructive_bg: Rgb,
    pub destructive_bg_hover: Rgb,
    pub on_destructive: Rgb,
    pub info: ToneColors,
    pub success: ToneColors,
    pub warning: ToneColors,
    pub error: ToneColors,
    pub neutral: ToneColors,
    pub live: ToneColors,
    pub video_backdrop: Rgb,
    pub overlay: Rgb,
    pub overlay_alpha: f32,
    pub overlay_text: Rgb,
    pub overlay_text_secondary: Rgb,
    pub scrim: Rgb,
    pub scrim_alpha: f32,
    pub shadow: Rgb,
    pub skeleton: Rgb,
}

impl Palette {
    pub fn new(mode: Mode, accent: Accent) -> Self {
        match mode {
            Mode::Light => light::palette(accent),
            Mode::Dark => dark::palette(accent),
        }
    }

    pub fn tone(&self, tone: Tone) -> ToneColors {
        match tone {
            Tone::Info => self.info,
            Tone::Success => self.success,
            Tone::Warning => self.warning,
            Tone::Error => self.error,
            Tone::Neutral => self.neutral,
            Tone::Live => self.live,
        }
    }

    pub fn avatar(&self, seed: &str) -> (Rgb, Rgb) {
        let hash = seed.bytes().fold(0x811c_9dc5_u32, |acc, byte| {
            (acc ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
        let mixed = u64::from(hash.wrapping_mul(0x9e37_79b1));
        let base = SEATS[((mixed * SEATS.len() as u64) >> 32) as usize];
        let colors = button_background(base);
        (colors.background, colors.text)
    }
}

const NIGHT_WINDOW_TINT: f32 = 0.06;

const NIGHT_SIDEBAR_TINT: f32 = 0.08;

pub(super) const OVERLAY_ALPHA: f32 = 0.86;

pub(super) struct Night {
    pub(super) ink: Rgb,
    pub(super) window: Rgb,
    pub(super) sidebar: Rgb,
}

impl Night {
    pub(super) fn new(base: Rgb) -> Self {
        let ink = ensure_contrast(base, NIGHT_WINDOW, AA_LARGE);
        Self {
            ink,
            window: NIGHT_WINDOW.mix(ink, NIGHT_WINDOW_TINT),
            sidebar: NIGHT_SIDEBAR.mix(ink, NIGHT_SIDEBAR_TINT),
        }
    }

    pub(super) fn overlay_text_secondary(&self) -> Rgb {
        let brightest = WHITE.mix(self.window, OVERLAY_ALPHA);
        ensure_contrast(LIGHT_TEXT.mix(self.window, 0.28), brightest, AA)
    }
}

pub fn soft_fill(surface: Rgb, ink: Rgb, amount: f32, text: Rgb) -> Rgb {
    let mut amount = amount;
    loop {
        let fill = surface.mix(ink, amount);
        if amount <= 0.0 || contrast(text, fill) >= AA {
            return fill;
        }
        amount -= 0.02;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filled {
    pub background: Rgb,
    pub text: Rgb,
}

pub fn button_background(base: Rgb) -> Filled {
    let (white, dark) = (contrast(base, WHITE), contrast(base, DARK_ON_ACCENT));
    let text = if white >= dark { WHITE } else { DARK_ON_ACCENT };
    Filled {
        background: ensure_contrast(base, text, AA),
        text,
    }
}

pub fn readable_on_all(color: Rgb, backgrounds: &[Rgb]) -> Rgb {
    backgrounds.iter().fold(color, |color, background| {
        ensure_contrast(color, *background, AA)
    })
}

pub fn graphic_on_all(color: Rgb, backgrounds: &[Rgb]) -> Rgb {
    backgrounds.iter().fold(color, |color, background| {
        ensure_contrast(color, *background, AA_LARGE)
    })
}
