use super::Rgb;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    Info,
    Success,
    Warning,
    Error,
    Neutral,
    Live,
}

impl Tone {
    pub const ALL: [Tone; 6] = [
        Tone::Info,
        Tone::Success,
        Tone::Warning,
        Tone::Error,
        Tone::Neutral,
        Tone::Live,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToneColors {
    pub solid: Rgb,
    pub text: Rgb,
    pub soft: Rgb,
    pub on_soft: Rgb,
}
