use iced_core::Color;

mod accent;
mod dark;
mod light;
mod palette;
mod rgb;
mod tone;

pub use accent::{Accent, Mode};
pub use palette::{Filled, Palette, button_background, graphic_on_all, readable_on_all, soft_fill};
pub use rgb::{Rgb, contrast, ensure_contrast};
pub use tone::{Tone, ToneColors};

pub const AA: f32 = 4.5;

pub const AA_LARGE: f32 = 3.0;

pub const WHITE: Rgb = Rgb::new(0xff, 0xff, 0xff);

pub const BLACK: Rgb = Rgb::new(0x00, 0x00, 0x00);

pub const SEATS: [Rgb; 8] = [
    Rgb::new(0x3a, 0x6f, 0xd8),
    Rgb::new(0x1a, 0x7f, 0x8c),
    Rgb::new(0x2e, 0x85, 0x48),
    Rgb::new(0xa3, 0x66, 0x00),
    Rgb::new(0xc4, 0x50, 0x1a),
    Rgb::new(0xcf, 0x3a, 0x4a),
    Rgb::new(0xc0, 0x48, 0x88),
    Rgb::new(0x87, 0x50, 0xc8),
];

const DARK_ON_ACCENT: Rgb = Rgb::new(0x1c, 0x1d, 0x22);
const LIGHT_TEXT: Rgb = Rgb::new(0xf5, 0xf5, 0xf7);
const NIGHT_WINDOW: Rgb = Rgb::new(0x15, 0x15, 0x18);
const NIGHT_SIDEBAR: Rgb = Rgb::new(0x0a, 0x0a, 0x0c);

const DAY_WINDOW: Rgb = Rgb::new(0xf7, 0xf7, 0xf8);
const DAY_SIDEBAR: Rgb = Rgb::new(0xec, 0xec, 0xee);
const DAY_TEXT: Rgb = Rgb::new(0x1f, 0x21, 0x26);
const DAY_BUTTON: Rgb = Rgb::new(0xe7, 0xe7, 0xeb);
const DAY_BUTTON_HOVER: Rgb = Rgb::new(0xda, 0xda, 0xdf);
const DAY_BUTTON_PRESSED: Rgb = Rgb::new(0xcd, 0xcd, 0xd3);
const DAY_BORDER: Rgb = Rgb::new(0xe0, 0xe0, 0xe5);
const DAY_BORDER_STRONG: Rgb = Rgb::new(0xb0, 0xb2, 0xba);
const DAY_OUTLINE: Rgb = Rgb::new(0x8c, 0x90, 0x9a);
const DAY_NEUTRAL: Rgb = Rgb::new(0x7a, 0x7c, 0x84);

const DESTRUCTIVE: Rgb = Rgb::new(0xc2, 0x1f, 0x33);
const DAY_DESTRUCTIVE_HOVER: Rgb = Rgb::new(0xa8, 0x1a, 0x2b);
const NIGHT_DESTRUCTIVE_HOVER: Rgb = Rgb::new(0xd4, 0x2a, 0x3f);

const DAY_SUCCESS: (Rgb, Rgb) = (Rgb::new(0x1e, 0x9e, 0x5e), Rgb::new(0x13, 0x70, 0x3f));
const DAY_WARNING: (Rgb, Rgb) = (Rgb::new(0xe0, 0xa0, 0x19), Rgb::new(0x8a, 0x5a, 0x00));
const DAY_ERROR: (Rgb, Rgb) = (Rgb::new(0xd7, 0x26, 0x3d), Rgb::new(0xb3, 0x19, 0x2b));
const DAY_LIVE: (Rgb, Rgb) = (Rgb::new(0xf0, 0x39, 0x2b), Rgb::new(0xc2, 0x2a, 0x1c));
const NIGHT_SUCCESS: (Rgb, Rgb) = (Rgb::new(0x2f, 0xb8, 0x72), Rgb::new(0x86, 0xe3, 0xad));
const NIGHT_WARNING: (Rgb, Rgb) = (Rgb::new(0xd0, 0x96, 0x24), Rgb::new(0xf6, 0xcf, 0x6b));
const NIGHT_ERROR: (Rgb, Rgb) = (Rgb::new(0xe5, 0x48, 0x4d), Rgb::new(0xff, 0x8f, 0x8a));
const NIGHT_LIVE: (Rgb, Rgb) = (Rgb::new(0xff, 0x4d, 0x3d), Rgb::new(0xff, 0x9a, 0x8c));

impl Rgb {
    pub fn color(self) -> Color {
        Color::from_rgb8(self.r, self.g, self.b)
    }

    pub fn alpha(self, alpha: f32) -> Color {
        Color::from_rgba8(self.r, self.g, self.b, alpha)
    }
}

impl Accent {
    pub fn rgb(self) -> Rgb {
        match self {
            Accent::Blue => Rgb::new(0x35, 0x84, 0xe4),
            Accent::Teal => Rgb::new(0x21, 0x90, 0xa4),
            Accent::Green => Rgb::new(0x3a, 0x94, 0x4a),
            Accent::Yellow => Rgb::new(0xc8, 0x88, 0x00),
            Accent::Orange => Rgb::new(0xed, 0x5b, 0x00),
            Accent::Red => Rgb::new(0xe6, 0x2d, 0x42),
            Accent::Pink => Rgb::new(0xd5, 0x61, 0x99),
            Accent::Purple => Rgb::new(0x91, 0x41, 0xac),
            Accent::Slate => Rgb::new(0x6f, 0x83, 0x96),
            Accent::Custom(rgb) => rgb,
        }
    }

    pub fn from_key(key: &str) -> Option<Accent> {
        let key = key.trim().to_lowercase();
        let named = match key.as_str() {
            "blue" | "azul" => Accent::Blue,
            "teal" | "turquesa" => Accent::Teal,
            "green" | "verde" => Accent::Green,
            "yellow" | "amarillo" => Accent::Yellow,
            "orange" | "naranja" => Accent::Orange,
            "red" | "rojo" => Accent::Red,
            "pink" | "rosa" => Accent::Pink,
            "purple" | "morado" => Accent::Purple,
            "slate" | "pizarra" => Accent::Slate,
            other => return Rgb::parse_hex(other).map(Accent::nearest),
        };
        Some(named)
    }

    pub fn from_unit(r: f64, g: f64, b: f64) -> Accent {
        Accent::nearest(Rgb::from_unit(r, g, b))
    }

    pub fn from_abgr(abgr: u32) -> Accent {
        let [r, g, b, _] = abgr.to_le_bytes();
        Accent::nearest(Rgb::new(r, g, b))
    }
}
