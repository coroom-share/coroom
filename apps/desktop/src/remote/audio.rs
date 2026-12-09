use super::*;

pub const SYNTHETIC_GAME_HZ: f64 = 440.0;

pub const SYNTHETIC_HOST_VOICE_HZ: f64 = 550.0;

pub const SYNTHETIC_GUEST_VOICE_HZ: f64 = 660.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAudioOptions {
    pub game: GameCapture,
    pub voice: bool,
    pub mic: Option<String>,
    pub speaker: Option<String>,
    pub frame_ms: u8,
    pub noise_suppression: bool,
    pub noise_quality: coroom_session::audio::processing::NoiseQuality,
}

impl Default for HostAudioOptions {
    fn default() -> Self {
        Self {
            game: GameCapture::System,
            voice: false,
            mic: None,
            speaker: None,
            frame_ms: 10,
            noise_suppression: true,
            noise_quality: coroom_session::audio::processing::NoiseQuality::default(),
        }
    }
}

pub fn parse_game_capture(values: &[String]) -> Result<GameCapture, String> {
    let mode = values.first().map(|value| value.to_ascii_lowercase());
    let arg = values.get(1);
    match (mode.as_deref(), arg) {
        (Some("none"), None) => Ok(GameCapture::None),
        (Some("system"), None) => Ok(GameCapture::System),
        (Some("app"), Some(name)) => Ok(GameCapture::App(name.clone())),
        (Some("app"), None) => Err("the application name is missing: --audio app NAME".into()),
        (Some("process"), Some(pid)) => pid
            .parse::<u32>()
            .map(GameCapture::Process)
            .map_err(|_| format!("'{pid}' is not a PID: --audio process PID")),
        (Some("process"), None) => Err("the PID is missing: --audio process PID".into()),
        (Some(mode @ ("apps-except" | "apps-only")), list) => {
            let keys: Vec<String> = list
                .map(|list| {
                    list.split(',')
                        .map(str::trim)
                        .filter(|key| !key.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            Ok(GameCapture::Apps(if mode == "apps-except" {
                AppFilter::AllExcept(keys)
            } else {
                AppFilter::Only(keys)
            }))
        }
        (Some(other), _) => Err(format!(
            "--audio does not understand '{other}' (use none, system, apps-except A,B, apps-only A,B, app NAME or process PID)"
        )),
        (None, _) => Err("--audio needs a mode".into()),
    }
}

pub fn idle_room_game_capture(excluded: Vec<String>) -> GameCapture {
    match coroom_session::audio::playing_apps() {
        Ok(_) => GameCapture::Apps(AppFilter::AllExcept(excluded)),
        Err(err) => {
            tracing::debug!(error = %err, "no per-application audio: the whole system's");
            GameCapture::System
        }
    }
}

pub fn host_audio(options: &HostAudioOptions, headless: bool) -> HostAudio {
    let frame_ms = options.frame_ms;
    if headless {
        let game = (options.game != GameCapture::None)
            .then(|| Box::new(ToneSource::new(SYNTHETIC_GAME_HZ, 2)) as Box<dyn AudioSource>);
        return HostAudio {
            game,
            game_bitrate: 0,
            frame_ms,
            voice: options
                .voice
                .then(|| synthetic_voice(SYNTHETIC_HOST_VOICE_HZ)),
            speaker: Some(Box::new(CaptureSink::new(1)) as Box<dyn AudioSink>),
        };
    }
    let game = match coroom_session::audio::game_source(&options.game) {
        Ok(game) => {
            match &game {
                Some(source) => tracing::info!(
                    capture = ?options.game,
                    format = ?source.format(),
                    "game audio"
                ),
                None => tracing::info!(capture = ?options.game, "no game audio"),
            }
            game
        }
        Err(err) => {
            tracing::warn!(error = %err, "no game audio");
            eprintln!("Warning: no game audio: {err}");
            None
        }
    };
    let voice = if options.voice {
        match coroom_session::audio::mic_source(options.mic.as_deref()) {
            Ok(mic) => {
                tracing::info!(mic = ?options.mic, format = ?mic.format(), "microphone");
                let mut voice = VoiceInput::new(mic);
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
    let speaker = match coroom_session::audio::playback_sink(
        options.speaker.as_deref(),
        AudioFormat::VOICE,
    ) {
        Ok(sink) => {
            tracing::info!(speaker = ?options.speaker, format = ?sink.format(), "audio output");
            Some(sink)
        }
        Err(err) => {
            tracing::warn!(error = %err, "no output for the guests' voices");
            eprintln!("Warning: the guests' voices will not be heard: {err}");
            None
        }
    };
    HostAudio {
        game,
        game_bitrate: 0,
        frame_ms,
        voice,
        speaker,
    }
}

pub(crate) fn synthetic_voice(freq: f64) -> VoiceInput {
    VoiceInput {
        processing: ProcessingOptions::NONE,
        ..VoiceInput::new(Box::new(ToneSource::new(freq, 1)))
    }
}
