use super::*;

pub const DEFAULT_NOTIFICATION_VOLUME: u8 = 80;

pub const DEFAULT_INTERFACE_VOLUME: u8 = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "NotificationsFile")]
pub struct Notifications {
    pub volume: u8,
    pub member_joined: EventSound,
    pub member_left: EventSound,
    pub chat_message: EventSound,
    pub join_request: EventSound,
    pub invitation: EventSound,
    pub admitted: EventSound,
    pub became_host: EventSound,
    pub friend_request: EventSound,
    pub interface_sounds: bool,
    pub interface_volume: u8,
}

impl Default for Notifications {
    fn default() -> Self {
        let tone = |event: SoundEvent| EventSound::tone(event.default_tone());
        Self {
            volume: DEFAULT_NOTIFICATION_VOLUME,
            member_joined: tone(SoundEvent::MemberJoined),
            member_left: tone(SoundEvent::MemberLeft),
            chat_message: tone(SoundEvent::ChatMessage),
            join_request: tone(SoundEvent::JoinRequest),
            invitation: tone(SoundEvent::Invitation),
            admitted: tone(SoundEvent::Admitted),
            became_host: tone(SoundEvent::BecameHost),
            friend_request: tone(SoundEvent::FriendRequest),
            interface_sounds: true,
            interface_volume: DEFAULT_INTERFACE_VOLUME,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct NotificationsFile {
    pub(super) volume: Option<toml::Value>,
    pub(super) member_joined: EventSoundFile,
    pub(super) member_left: EventSoundFile,
    pub(super) chat_message: EventSoundFile,
    pub(super) join_request: EventSoundFile,
    pub(super) invitation: EventSoundFile,
    pub(super) admitted: EventSoundFile,
    pub(super) became_host: EventSoundFile,
    pub(super) friend_request: EventSoundFile,
    pub(super) interface_sounds: Option<toml::Value>,
    pub(super) interface_volume: Option<toml::Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct EventSoundFile {
    pub(super) tone: Option<toml::Value>,
    pub(super) file: Option<toml::Value>,
}

impl EventSoundFile {
    pub(super) fn into_sound(self, event: SoundEvent) -> EventSound {
        let tone = self
            .tone
            .and_then(|tone| SoundChoice::try_from(tone.as_str()?.to_owned()).ok())
            .unwrap_or(SoundChoice::Tone(event.default_tone()));
        let file = self.file.and_then(|file| file.as_str().map(PathBuf::from));
        EventSound { tone, file }
    }
}

impl From<NotificationsFile> for Notifications {
    fn from(file: NotificationsFile) -> Self {
        let volume = file
            .volume
            .and_then(|volume| volume.as_integer())
            .map_or(DEFAULT_NOTIFICATION_VOLUME, |volume| {
                volume.clamp(0, 100) as u8
            });
        Self {
            volume,
            member_joined: file.member_joined.into_sound(SoundEvent::MemberJoined),
            member_left: file.member_left.into_sound(SoundEvent::MemberLeft),
            chat_message: file.chat_message.into_sound(SoundEvent::ChatMessage),
            join_request: file.join_request.into_sound(SoundEvent::JoinRequest),
            invitation: file.invitation.into_sound(SoundEvent::Invitation),
            admitted: file.admitted.into_sound(SoundEvent::Admitted),
            became_host: file.became_host.into_sound(SoundEvent::BecameHost),
            friend_request: file.friend_request.into_sound(SoundEvent::FriendRequest),
            interface_sounds: file
                .interface_sounds
                .and_then(|on| on.as_bool())
                .unwrap_or(true),
            interface_volume: file
                .interface_volume
                .and_then(|volume| volume.as_integer())
                .map_or(DEFAULT_INTERFACE_VOLUME, |volume| {
                    volume.clamp(0, 100) as u8
                }),
        }
    }
}

impl Notifications {
    pub fn sound(&self, event: SoundEvent) -> &EventSound {
        match event {
            SoundEvent::MemberJoined => &self.member_joined,
            SoundEvent::MemberLeft => &self.member_left,
            SoundEvent::ChatMessage => &self.chat_message,
            SoundEvent::JoinRequest => &self.join_request,
            SoundEvent::Invitation => &self.invitation,
            SoundEvent::Admitted => &self.admitted,
            SoundEvent::BecameHost => &self.became_host,
            SoundEvent::FriendRequest => &self.friend_request,
        }
    }

    pub fn sound_mut(&mut self, event: SoundEvent) -> &mut EventSound {
        match event {
            SoundEvent::MemberJoined => &mut self.member_joined,
            SoundEvent::MemberLeft => &mut self.member_left,
            SoundEvent::ChatMessage => &mut self.chat_message,
            SoundEvent::JoinRequest => &mut self.join_request,
            SoundEvent::Invitation => &mut self.invitation,
            SoundEvent::Admitted => &mut self.admitted,
            SoundEvent::BecameHost => &mut self.became_host,
            SoundEvent::FriendRequest => &mut self.friend_request,
        }
    }

    pub fn gain(&self) -> f32 {
        let fraction = f32::from(self.volume.min(100)) / 100.0;
        fraction * fraction
    }

    pub fn interface_gain(&self) -> f32 {
        if !self.interface_sounds {
            return 0.0;
        }
        let fraction = f32::from(self.interface_volume.min(100)) / 100.0;
        fraction * fraction
    }
}
