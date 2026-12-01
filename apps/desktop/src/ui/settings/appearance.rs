use super::*;

pub const FILE_NAME: &str = "settings.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MotionChoice {
    #[default]
    System,
    Reduced,
    Full,
}

impl MotionChoice {
    pub fn apply(self, system: Motion) -> Motion {
        match self {
            Self::System => system,
            Self::Reduced => system.with_reduced(true),
            Self::Full if system.is_off() => Motion::FULL,
            Self::Full => system.with_reduced(false),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: ThemeChoice,
    pub accent: String,
    pub motion: MotionChoice,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            accent: "system".to_owned(),
            motion: MotionChoice::System,
        }
    }
}
