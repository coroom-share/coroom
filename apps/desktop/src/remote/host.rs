use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostOptions {
    pub net: NetOptions,
    pub source: Source,
    pub share: coroom_session::capture::ShareChoice,
    pub input_token: Option<String>,
    pub video: LoopbackConfig,
    pub codec: Option<Codec>,
    pub encoder: Option<Backend>,
    pub auto_allow: AutoAllow,
    pub guests_muted: bool,
    pub gamepad_to_keys: bool,
    pub audio: HostAudioOptions,
    pub invites: Vec<String>,
}

pub fn host_encoders(
    codec: Option<Codec>,
    encoder: Option<Backend>,
) -> Result<EncoderSet, RoomError> {
    let set = EncoderSet::probe()
        .with_calibration_cache(Some(default_data_dir().join("calibration.json")))
        .only_codec(codec)
        .only_backend(encoder);
    if set.is_empty() {
        return Err(RoomError::NoEncoder {
            codec,
            backend: encoder,
        });
    }
    let available: Vec<String> = set
        .available()
        .iter()
        .map(|(codec, backend)| format!("{codec}/{backend}"))
        .collect();
    tracing::info!(?codec, ?encoder, encoders = ?available, "host encoders");
    Ok(set)
}

pub fn start_host(identity: Identity, options: &HostOptions) -> Result<RemoteSession, RoomError> {
    let on_token = crate::portal::restore_token_sink(options.share.kind);
    let mut session = prepare_host(identity, options, on_token)?;
    start_prepared_host(&mut session)?;
    Ok(session)
}

pub fn start_prepared_host(session: &mut RemoteSession) -> Result<(), RoomError> {
    session.start().map_err(RoomError::Session)
}

pub fn prepare_host(
    identity: Identity,
    options: &HostOptions,
    on_token: Option<coroom_session::capture::RestoreTokenSink>,
) -> Result<RemoteSession, RoomError> {
    let mut config = remote_config(&options.net).map_err(RoomError::Config)?;
    config.guests_muted = options.guests_muted;
    let encoders = host_encoders(options.codec, options.encoder)?;
    let (capturer, share) = share_source(
        options.source,
        &options.share,
        options.input_token.clone(),
        options.video,
        on_token,
    )?;
    let sink = platform_sink(SinkOptions {
        gamepad_to_keys: options.gamepad_to_keys,
        eis: share.map(eis_provider),
    });
    let audio = host_audio(&options.audio, options.net.headless);
    Ok(RemoteSession::host_with_sink(
        identity,
        config,
        capturer,
        encoders,
        options.video,
        Arc::new(LatencyLedger::new()),
        sink,
    )
    .with_host_audio(audio))
}

pub fn share_source(
    source: Source,
    share: &coroom_session::capture::ShareChoice,
    input_token: Option<String>,
    video: LoopbackConfig,
    on_token: Option<coroom_session::capture::RestoreTokenSink>,
) -> Result<
    (
        Box<dyn coroom_session::capture::Capturer>,
        Option<coroom_session::capture::RemoteDesktopShare>,
    ),
    RoomError,
> {
    match source {
        Source::Screen => {
            coroom_session::capture::share_capturer_with_input(share, input_token, on_token)
                .map_err(RoomError::Capture)
        }
        Source::Synthetic | Source::Nothing => Ok((
            make_capturer(&ProbeOptions::h264(source, video)).map_err(RoomError::TestSource)?,
            None,
        )),
    }
}
