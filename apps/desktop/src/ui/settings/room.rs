use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub guests_muted: bool,
    #[serde(rename = "chat_sound", skip_serializing)]
    pub legacy_chat_sound: Option<bool>,
    #[serde(rename = "chat_sound_file", skip_serializing)]
    pub legacy_chat_sound_file: Option<PathBuf>,
    pub chat_notifications: bool,
    pub chat_bubbles: bool,
    pub talking_overlay: bool,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            guests_muted: false,
            legacy_chat_sound: None,
            legacy_chat_sound_file: None,
            chat_notifications: true,
            chat_bubbles: true,
            talking_overlay: true,
        }
    }
}
