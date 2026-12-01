use super::*;

pub const AUDIO_REFRESH: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsPage {
    #[default]
    Help,
    Network,
    Audio,
    Video,
    Room,
    Notifications,
    Gamepads,
    Shortcuts,
    Appearance,
    About,
}

impl SettingsPage {
    pub const ALL: [SettingsPage; 10] = [
        SettingsPage::Help,
        SettingsPage::Network,
        SettingsPage::Audio,
        SettingsPage::Video,
        SettingsPage::Room,
        SettingsPage::Notifications,
        SettingsPage::Gamepads,
        SettingsPage::Shortcuts,
        SettingsPage::Appearance,
        SettingsPage::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SettingsPage::Help => t!("readiness-page"),
            SettingsPage::Network => t!("settings-server-and-network"),
            SettingsPage::Audio => t!("settings-audio-and-voice"),
            SettingsPage::Video => t!("settings-video"),
            SettingsPage::Room => t!("settings-room"),
            SettingsPage::Notifications => t!("settings-notifications"),
            SettingsPage::Gamepads => t!("settings-controllers"),
            SettingsPage::Shortcuts => t!("settings-shortcuts-keyboard"),
            SettingsPage::Appearance => t!("settings-appearance"),
            SettingsPage::About => t!("settings-about"),
        }
    }

    pub(super) fn icon(self) -> Icon {
        match self {
            SettingsPage::Help => Icon::Stethoscope,
            SettingsPage::Network => Icon::Server,
            SettingsPage::Audio => Icon::Headphones,
            SettingsPage::Video => Icon::Monitor,
            SettingsPage::Room => Icon::Users,
            SettingsPage::Notifications => Icon::Bell,
            SettingsPage::Gamepads => Icon::Gamepad,
            SettingsPage::Shortcuts => Icon::Keyboard,
            SettingsPage::Appearance => Icon::Palette,
            SettingsPage::About => Icon::Info,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capture {
    Shortcut(usize),
    PushToTalk,
}
