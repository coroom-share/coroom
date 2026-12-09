use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinAudioOptions {
    pub disabled: bool,
    pub mute_game: bool,
    pub voice: bool,
    pub ptt: Option<String>,
    pub mic: Option<String>,
    pub speaker: Option<String>,
    pub noise_suppression: bool,
    pub noise_quality: coroom_session::audio::processing::NoiseQuality,
}

impl Default for JoinAudioOptions {
    fn default() -> Self {
        Self {
            disabled: false,
            mute_game: false,
            voice: false,
            ptt: None,
            mic: None,
            speaker: None,
            noise_suppression: true,
            noise_quality: coroom_session::audio::processing::NoiseQuality::default(),
        }
    }
}

pub fn guest_audio(options: &JoinAudioOptions, headless: bool) -> Option<GuestAudio> {
    if options.disabled {
        return None;
    }
    let talk = if options.ptt.is_some() {
        TalkMode::PushToTalk
    } else {
        TalkMode::VoiceActivity
    };
    if headless {
        return Some(GuestAudio {
            speaker: Some(Box::new(CaptureSink::new(2))),
            voice: options.voice.then(|| VoiceInput {
                talk,
                ..synthetic_voice(SYNTHETIC_GUEST_VOICE_HZ)
            }),
            mute_game: options.mute_game,
            frame_ms: 10,
        });
    }
    let speaker =
        match coroom_session::audio::playback_sink(options.speaker.as_deref(), AudioFormat::GAME) {
            Ok(sink) => {
                tracing::info!(speaker = ?options.speaker, format = ?sink.format(), "audio output");
                Some(sink)
            }
            Err(err) => {
                tracing::warn!(error = %err, "no audio output");
                eprintln!("Warning: no audio output: {err}");
                None
            }
        };
    let voice = if options.voice {
        match coroom_session::audio::mic_source(options.mic.as_deref()) {
            Ok(mic) => {
                tracing::info!(mic = ?options.mic, format = ?mic.format(), "microphone");
                let mut voice = VoiceInput {
                    talk,
                    ..VoiceInput::new(mic)
                };
                voice.processing.noise_suppression = options.noise_suppression;
                voice.processing.noise_quality = options.noise_quality;
                Some(voice)
            }
            Err(err) => {
                tracing::warn!(error = %err, "no microphone");
                eprintln!("Warning: no microphone: {err}");
                None
            }
        }
    } else {
        None
    };
    Some(GuestAudio {
        speaker,
        voice,
        mute_game: options.mute_game,
        frame_ms: 10,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinOptions {
    pub net: NetOptions,
    pub code: String,
    pub first_invitation: bool,
    pub frames: Option<u64>,
    pub decoder: Option<DecoderBackend>,
    pub input_script: Option<PathBuf>,
    pub audio: JoinAudioOptions,
    pub yuv444: bool,
    pub hdr: bool,
}
