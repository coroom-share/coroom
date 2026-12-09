use super::*;

#[derive(Clone)]
pub(crate) struct StartGate(Arc<(Mutex<bool>, Condvar)>);

impl StartGate {
    pub(crate) fn new() -> Self {
        Self(Arc::new((Mutex::new(false), Condvar::new())))
    }

    pub(crate) fn watch(
        &self,
        timeout: Duration,
        notify: Notify,
        event: impl FnOnce() -> Event + Send + 'static,
    ) {
        let gate = self.clone();
        let spawned = thread::Builder::new()
            .name("coroom-plazo".into())
            .spawn(move || {
                let (decided, wake) = &*gate.0;
                let deadline = Instant::now() + timeout;
                let mut done = lock(decided);
                while !*done {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    done = wake
                        .wait_timeout(done, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
                if !*done {
                    *done = true;
                    drop(done);
                    tracing::warn!(?timeout, "start past the deadline");
                    notify(Message::Event(event()));
                }
            });
        if let Err(err) = spawned {
            tracing::warn!(error = %err, "no deadline for the start");
        }
    }

    pub(crate) fn settle(&self) -> bool {
        let (decided, wake) = &*self.0;
        let mut done = lock(decided);
        if *done {
            return false;
        }
        *done = true;
        wake.notify_all();
        true
    }
}

pub fn account_options(server: &ServerEntry) -> AccountOptions {
    AccountOptions {
        server: Some(server.url.clone()),
        trust_fingerprint: server.fingerprint.clone(),
        tcp_port: server.tcp_port,
        data_dir: crate::ui::settings::explicit_data_dir(),
        headless: false,
    }
}

pub(crate) fn net_options(options: &AccountOptions, settings: &Settings) -> NetOptions {
    NetOptions {
        server: options.server.clone(),
        dev_token: None,
        trust_fingerprint: options.trust_fingerprint.clone(),
        force_relay: settings.network.force_relay,
        port_mapping: settings.network.port_mapping,
        data_dir: options.data_dir.clone(),
        headless: false,
        local_port: Some(settings.network.local_port).filter(|port| *port != 0),
        #[cfg(debug_assertions)]
        insecure_no_sframe: false,
    }
}

pub(crate) fn share_options(source: SourceChoice) -> ShareOptions {
    let (targets, targets_error) = match source {
        SourceChoice::Synthetic | SourceChoice::Nothing => (Vec::new(), None),
        SourceChoice::Screen | SourceChoice::App => {
            match coroom_session::capture::share_targets(source.kind()) {
                Ok(targets) => (targets, None),
                Err(err) => {
                    tracing::warn!(%err, ?source, "could not list the targets");
                    (
                        Vec::new(),
                        Some(crate::remote::RoomError::Capture(err).user_text()),
                    )
                }
            }
        }
    };
    ShareOptions {
        source,
        targets,
        targets_error,
        apps: coroom_session::audio::playing_apps().map_err(|err| err.to_string()),
    }
}

pub fn join_options(options: &AccountOptions, settings: &Settings, code: String) -> JoinOptions {
    let audio = &settings.audio;
    JoinOptions {
        net: net_options(options, settings),
        code,
        first_invitation: false,
        frames: None,
        decoder: match settings.video.decoder {
            DecoderChoice::Auto => None,
            DecoderChoice::Software => Some(coroom_session::codec::DecoderBackend::Software),
        },
        input_script: None,
        audio: JoinAudioOptions {
            disabled: false,
            mute_game: false,
            voice: audio.voice,
            ptt: (audio.voice_mode == VoiceMode::PushToTalk)
                .then(|| audio.push_to_talk_key.clone()),
            mic: audio.microphone.clone(),
            speaker: audio.speaker.clone(),
            noise_suppression: audio.noise_suppression,
            noise_quality: audio.noise_quality.processing(),
        },
        yuv444: settings.video.chroma_444,
        hdr: settings.video.hdr,
    }
}

pub(crate) fn account_info(server: ServerEntry, signed: account::SignedIn) -> AccountInfo {
    AccountInfo {
        server,
        username: signed.credentials.username,
        display_name: signed.credentials.display_name,
        user_id: signed.credentials.user_id,
        device: signed.device,
        fingerprint: signed.fingerprint,
        avatar: signed.avatar,
    }
}
