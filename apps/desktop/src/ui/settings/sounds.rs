use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SoundEvent {
    MemberJoined,
    MemberLeft,
    ChatMessage,
    JoinRequest,
    Invitation,
    Admitted,
    BecameHost,
    FriendRequest,
}

impl SoundEvent {
    pub const ALL: [SoundEvent; 8] = [
        SoundEvent::MemberJoined,
        SoundEvent::MemberLeft,
        SoundEvent::ChatMessage,
        SoundEvent::JoinRequest,
        SoundEvent::Invitation,
        SoundEvent::Admitted,
        SoundEvent::BecameHost,
        SoundEvent::FriendRequest,
    ];

    pub const fn default_tone(self) -> Builtin {
        match self {
            SoundEvent::MemberJoined => Builtin::Rise,
            SoundEvent::MemberLeft => Builtin::Fall,
            SoundEvent::ChatMessage => Builtin::Chime,
            SoundEvent::JoinRequest => Builtin::Knock,
            SoundEvent::Invitation => Builtin::Bells,
            SoundEvent::Admitted => Builtin::Arpeggio,
            SoundEvent::BecameHost => Builtin::Chord,
            SoundEvent::FriendRequest => Builtin::Bubble,
        }
    }

    pub const fn priority(self) -> u8 {
        match self {
            SoundEvent::JoinRequest | SoundEvent::BecameHost => 3,
            SoundEvent::Invitation | SoundEvent::Admitted => 2,
            SoundEvent::FriendRequest => 1,
            SoundEvent::MemberJoined | SoundEvent::MemberLeft | SoundEvent::ChatMessage => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum SoundChoice {
    Off,
    File,
    Tone(Builtin),
}

impl From<SoundChoice> for String {
    fn from(choice: SoundChoice) -> String {
        match choice {
            SoundChoice::Off => "off".to_owned(),
            SoundChoice::File => "file".to_owned(),
            SoundChoice::Tone(tone) => tone.key().to_owned(),
        }
    }
}

impl TryFrom<String> for SoundChoice {
    type Error = String;

    fn try_from(key: String) -> Result<Self, String> {
        match key.as_str() {
            "off" => Ok(SoundChoice::Off),
            "file" => Ok(SoundChoice::File),
            other => Builtin::from_key(other)
                .map(SoundChoice::Tone)
                .ok_or_else(|| format!("tono desconocido: {other}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventSound {
    pub tone: SoundChoice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
}

impl EventSound {
    pub const fn tone(tone: Builtin) -> Self {
        Self {
            tone: SoundChoice::Tone(tone),
            file: None,
        }
    }

    pub fn is_on(&self) -> bool {
        match self.tone {
            SoundChoice::Off => false,
            SoundChoice::File => self.file.is_some(),
            SoundChoice::Tone(_) => true,
        }
    }
}
