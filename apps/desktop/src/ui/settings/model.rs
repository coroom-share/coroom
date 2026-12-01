use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub video: Video,
    pub audio: Audio,
    pub input: Input,
    pub network: Network,
    pub room: Room,
    pub notifications: Notifications,
    pub updates: Updates,
    pub servers: Vec<ServerEntry>,
    pub peers: Vec<KnownPeer>,
}

pub const FPS_CHOICES: [u32; 3] = [30, 60, 120];

impl Settings {
    pub fn sanitized(mut self) -> Self {
        if !FPS_CHOICES.contains(&self.video.fps) {
            self.video.fps = Video::default().fps;
        }
        if self.video.preset != QualityPreset::Custom
            && QualityPreset::matching(&self.video) != self.video.preset
        {
            self.video.preset = QualityPreset::matching(&self.video);
        }
        if !self.input.shortcuts.is_valid() {
            self.input.shortcuts.free_new();
        }
        if !self.input.shortcuts.is_valid() {
            self.input.shortcuts = Shortcuts::default();
        }
        self.input.preferred_slot = self.input.preferred_slot.min(8);
        if coroom_session::input::keymap::keycode_from_name(&self.audio.push_to_talk_key).is_none()
        {
            self.audio.push_to_talk_key = Audio::default().push_to_talk_key;
        }
        for volume in self.audio.voice_volumes.values_mut() {
            *volume = (*volume).min(MAX_VOICE_VOLUME);
        }
        self.audio
            .voice_volumes
            .retain(|_, volume| *volume != DEFAULT_VOICE_VOLUME);
        self.audio.game_volume = self.audio.game_volume.min(MAX_VOICE_VOLUME);
        self.migrate_chat_sound();
        self.notifications.volume = self.notifications.volume.min(100);
        for event in SoundEvent::ALL {
            let sound = self.notifications.sound_mut(event);
            if sound.tone == SoundChoice::File && sound.file.is_none() {
                sound.tone = SoundChoice::Tone(event.default_tone());
            }
        }
        self.audio.mic_volume = self.audio.mic_volume.min(MAX_VOICE_VOLUME);
        let mut seen = std::collections::BTreeSet::new();
        self.servers
            .retain(|server| seen.insert(server.url.clone()));
        self.peers.truncate(64);
        if !crate::update::INTERVAL_CHOICES.contains(&self.updates.interval_hours) {
            self.updates.interval_hours = Updates::default().interval_hours;
        }
        self
    }

    pub(super) fn migrate_chat_sound(&mut self) {
        let on = self.room.legacy_chat_sound.take();
        let file = self.room.legacy_chat_sound_file.take();
        if on.is_none() && file.is_none() {
            return;
        }
        let chat = &mut self.notifications.chat_message;
        if file.is_some() {
            chat.file = file;
        }
        chat.tone = match on {
            Some(false) => SoundChoice::Off,
            _ if chat.file.is_some() => SoundChoice::File,
            _ => SoundChoice::Tone(SoundEvent::ChatMessage.default_tone()),
        };
    }

    pub fn load(path: &Path) -> (Settings, Option<String>) {
        match std::fs::read_to_string(path) {
            Ok(text) => match toml::from_str::<Settings>(&text) {
                Ok(settings) => (settings.sanitized(), None),
                Err(err) => {
                    tracing::warn!(path = %path.display(), error = %err.message(), "the settings are not valid TOML");
                    (Settings::default(), Some(unreadable()))
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => (Settings::default(), None),
            Err(err) => {
                tracing::warn!(path = %path.display(), error = %err, "could not read the settings");
                (Settings::default(), Some(unreadable()))
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = toml::to_string_pretty(self)
            .map_err(|err| t!("settings-could-not-prepare-settings", err = err))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|err| {
                t!(
                    "settings-could-not-create-err",
                    display = dir.display(),
                    err = err
                )
            })?;
        }
        let temporary = temporary_path(path);
        std::fs::write(&temporary, text)
            .map_err(|err| t!("settings-could-not-save-settings", err = err))?;
        std::fs::rename(&temporary, path)
            .map_err(|err| t!("settings-could-not-save-settings", err = err))
    }

    pub fn remember_server(&mut self, server: ServerEntry) {
        self.servers.retain(|known| known.url != server.url);
        self.servers.insert(0, server);
        self.servers.truncate(12);
    }

    pub fn forget_server(&mut self, url: &str) {
        self.servers.retain(|known| known.url != url);
    }

    pub fn remember_peer(&mut self, peer: KnownPeer) {
        self.peers
            .retain(|known| known.fingerprint != peer.fingerprint);
        self.peers.insert(0, peer);
        self.peers.truncate(64);
    }
}

fn unreadable() -> String {
    t!(
        "settings-could-not-read-settings",
        path = crate::logging::log_path().display().to_string()
    )
}
