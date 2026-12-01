use super::Rgb;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Accent {
    #[default]
    Blue,
    Teal,
    Green,
    Yellow,
    Orange,
    Red,
    Pink,
    Purple,
    Slate,
    Custom(Rgb),
}

impl Accent {
    pub const NAMED: [Accent; 9] = [
        Accent::Blue,
        Accent::Teal,
        Accent::Green,
        Accent::Yellow,
        Accent::Orange,
        Accent::Red,
        Accent::Pink,
        Accent::Purple,
        Accent::Slate,
    ];

    pub fn label(self) -> String {
        match self {
            Accent::Blue => "Blue".to_owned(),
            Accent::Teal => "Teal".to_owned(),
            Accent::Green => "Green".to_owned(),
            Accent::Yellow => "Yellow".to_owned(),
            Accent::Orange => "Orange".to_owned(),
            Accent::Red => "Red".to_owned(),
            Accent::Pink => "Pink".to_owned(),
            Accent::Purple => "Purple".to_owned(),
            Accent::Slate => "Slate".to_owned(),
            Accent::Custom(rgb) => format!("Custom ({})", rgb.to_hex()),
        }
    }

    pub fn key(self) -> String {
        match self {
            Accent::Custom(rgb) => rgb.to_hex(),
            named => named.label().to_lowercase(),
        }
    }

    pub fn nearest(rgb: Rgb) -> Accent {
        Accent::NAMED
            .into_iter()
            .find(|accent| accent.rgb() == rgb)
            .unwrap_or(Accent::Custom(rgb))
    }
}
