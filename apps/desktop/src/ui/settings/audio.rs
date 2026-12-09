use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VoiceMode {
    #[default]
    Activity,
    PushToTalk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoiseQuality {
    Basic,
    #[default]
    Standard,
    Maximum,
}

impl NoiseQuality {
    pub const ALL: [NoiseQuality; 3] = [Self::Basic, Self::Standard, Self::Maximum];

    pub fn processing(self) -> coroom_session::audio::processing::NoiseQuality {
        match self {
            Self::Basic => coroom_session::audio::processing::NoiseQuality::Basic,
            Self::Standard => coroom_session::audio::processing::NoiseQuality::Standard,
            Self::Maximum => coroom_session::audio::processing::NoiseQuality::Maximum,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Audio {
    pub voice: bool,
    pub microphone: Option<String>,
    pub speaker: Option<String>,
    pub voice_mode: VoiceMode,
    pub push_to_talk_key: String,
    pub noise_suppression: bool,
    pub noise_quality: NoiseQuality,
    pub excluded_apps: Vec<RememberedApp>,
    pub host_voice: bool,
    #[serde(default)]
    pub voice_volumes: BTreeMap<String, u8>,
    #[serde(default)]
    pub voice_muted: BTreeSet<String>,
    pub game_volume: u8,
    pub mic_volume: u8,
}

pub const DEFAULT_VOICE_VOLUME: u8 = 100;

pub const MAX_VOICE_VOLUME: u8 = 200;

pub fn voice_gain(percent: u8) -> f32 {
    f32::from(percent.min(MAX_VOICE_VOLUME)) / 100.0
}

impl Audio {
    pub fn voice_volume(&self, name: &str) -> u8 {
        self.voice_volumes
            .get(name)
            .copied()
            .unwrap_or(DEFAULT_VOICE_VOLUME)
    }

    pub fn set_voice_volume(&mut self, name: &str, percent: u8) {
        let percent = percent.min(MAX_VOICE_VOLUME);
        if percent == DEFAULT_VOICE_VOLUME {
            self.voice_volumes.remove(name);
        } else {
            self.voice_volumes.insert(name.to_owned(), percent);
        }
    }

    pub fn voice_muted(&self, name: &str) -> bool {
        self.voice_muted.contains(name)
    }

    pub fn set_voice_muted(&mut self, name: &str, muted: bool) {
        if muted {
            self.voice_muted.insert(name.to_owned());
        } else {
            self.voice_muted.remove(name);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedApp {
    pub key: String,
    pub name: String,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            voice: true,
            microphone: None,
            speaker: None,
            voice_mode: VoiceMode::Activity,
            push_to_talk_key: "F12".to_owned(),
            noise_suppression: true,
            noise_quality: NoiseQuality::Standard,
            excluded_apps: Vec::new(),
            host_voice: true,
            voice_volumes: BTreeMap::new(),
            voice_muted: BTreeSet::new(),
            game_volume: DEFAULT_VOICE_VOLUME,
            mic_volume: DEFAULT_VOICE_VOLUME,
        }
    }
}
