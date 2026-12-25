use super::mic::ClosedMic;
use super::*;

pub(super) fn pad_state_event(guest: &Guest, slot: u8) -> UiEvent {
    let pads = lock(&guest.pads).pads();
    let report = guest.input.pad_report(slot);
    let host = match report.as_ref().map(|report| &report.state) {
        Some(HostPadState::Ready) => Some("ready"),
        Some(HostPadState::Paused) => Some("paused"),
        Some(HostPadState::Failed(reason)) => {
            tracing::warn!(slot, %reason, "the host could not create the controller");
            Some("failed")
        }
        None => None,
    };
    UiEvent::PadState {
        slot,
        pad: pads
            .iter()
            .find(|pad| pad.active)
            .map(|pad| pad.key.name.clone()),
        connected: pads.len(),
        raw: guest.input.pad_mode(slot),
        host,
        note: report
            .and_then(|report| report.note)
            .and_then(sentence::pad_note),
    }
}

pub(super) fn decoders_line(choices: &[AndroidChoice]) -> String {
    if choices.is_empty() {
        return "none".to_owned();
    }
    choices
        .iter()
        .map(|choice| {
            let names: Vec<&str> = choice
                .components
                .iter()
                .map(|info| info.name.as_str())
                .collect();
            format!("{}: {}", choice.codec, names.join(", "))
        })
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

pub(super) fn decoder_line(choices: &[AndroidChoice], codec: Codec) -> String {
    let Some(choice) = choices.iter().find(|choice| choice.codec == codec) else {
        return format!("{codec}: no MediaCodec component");
    };
    let mut names = choice.components.iter().map(|info| info.name.as_str());
    let first = names.next().unwrap_or("?");
    let rest: Vec<&str> = names.collect();
    if rest.is_empty() {
        format!("{codec} with MediaCodec {first}")
    } else {
        format!(
            "{codec} with MediaCodec {first} (fallback: {})",
            rest.join(", ")
        )
    }
}

pub(super) fn stats_json(
    summary: &LatencySummary,
    link: Option<&LinkSummary>,
    relayed: bool,
) -> serde_json::Value {
    serde_json::json!({
        "rtt_ms": link.map(|link| link.rtt_ms),
        "loss_percent": link.map(|link| link.loss_percent),
        "target_kbps": link.map(|link| link.target_kbps),
        "relayed": relayed,
        "fps": summary.fps_recent,
        "kbps": summary.bitrate_recent_kbps,
        "latency_ms": summary.total.p50_us as f64 / 1000.0,
        "latency_p95_ms": summary.total.p95_us as f64 / 1000.0,
    })
}

pub(super) fn remote_config(
    store: &dyn AccountStorage,
    server: Option<String>,
) -> Result<RemoteConfig, Failure> {
    let options = ServerOptions {
        server,
        trust_fingerprint: None,
        tcp_port: None,
    };
    let session = account::session(store, &options)?;
    let mut config = RemoteConfig::new(
        session.credentials.server.clone(),
        session.credentials.token.clone(),
        session.trust,
    );
    config.can_host = false;
    Ok(config)
}

pub(super) fn guest_audio(request: &JoinRequest, emit: &Emit) -> GuestAudio {
    let speaker = match coroom_session::audio::playback_sink(None, AudioFormat::GAME) {
        Ok(sink) => Some(sink),
        Err(err) => {
            tracing::warn!(error = %err, "no game audio");
            emit(UiEvent::Warning {
                sentence: sentence::audio(&AudioIssue::SpeakerUnavailable(err)),
            });
            None
        }
    };
    let voice = match coroom_session::audio::mic_source(None) {
        Ok(mic) => Some(VoiceInput {
            talk: TalkMode::VoiceActivity,
            ..VoiceInput::new(if request.mic {
                mic
            } else {
                Box::new(ClosedMic(mic))
            })
        }),
        Err(err) => {
            tracing::warn!(error = %err, "no microphone");
            if request.mic {
                emit(UiEvent::Warning {
                    sentence: sentence::audio(&AudioIssue::MicUnavailable(err)),
                });
            }
            None
        }
    };
    GuestAudio {
        speaker,
        voice,
        mute_game: false,
        frame_ms: 10,
    }
}
