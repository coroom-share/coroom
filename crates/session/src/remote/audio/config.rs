use coroom_audio::processing::ProcessingOptions;
use coroom_audio::{AudioSink, AudioSource};

use super::DEFAULT_VOICE_BITRATE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TalkMode {
    #[default]
    VoiceActivity,
    PushToTalk,
}

pub struct VoiceInput {
    pub mic: Box<dyn AudioSource>,
    pub processing: ProcessingOptions,
    pub talk: TalkMode,
    pub bitrate: u32,
}

impl VoiceInput {
    pub fn new(mic: Box<dyn AudioSource>) -> Self {
        Self {
            mic,
            processing: ProcessingOptions::default(),
            talk: TalkMode::VoiceActivity,
            bitrate: DEFAULT_VOICE_BITRATE,
        }
    }
}

#[derive(Default)]
pub struct HostAudio {
    pub game: Option<Box<dyn AudioSource>>,
    pub game_bitrate: u32,
    pub frame_ms: u8,
    pub voice: Option<VoiceInput>,
    pub speaker: Option<Box<dyn AudioSink>>,
}

#[derive(Default)]
pub struct GuestAudio {
    pub speaker: Option<Box<dyn AudioSink>>,
    pub voice: Option<VoiceInput>,
    pub mute_game: bool,
    pub frame_ms: u8,
}
