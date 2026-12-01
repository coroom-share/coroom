use super::*;

pub(crate) fn forget_credentials(url: &str) -> Result<(), String> {
    let store = AccountStore::new(None, false);
    if store.last_server().as_deref() == Some(url) {
        store.set_last_server("");
    }
    store.delete(url)
}

pub(crate) fn restore(servers: &[ServerEntry]) -> Event {
    let store = AccountStore::new(None, false);
    let Some(last) = store.last_server() else {
        return Event::NoSavedSession;
    };
    let server = servers
        .iter()
        .find(|server| server.url == last)
        .cloned()
        .unwrap_or(ServerEntry {
            url: last,
            fingerprint: None,
            tcp_port: None,
            username: None,
        });
    resume_from(&store, server)
}

pub(crate) fn resume_server(server: ServerEntry) -> Event {
    let store = AccountStore::new(None, false);
    let event = resume_from(&store, server.clone());
    if matches!(event, Event::SignedIn(Ok(_))) {
        store.set_last_server(&server.url);
    }
    event
}

pub(crate) fn resume_from(store: &AccountStore, server: ServerEntry) -> Event {
    let mut options = account_options(&server);
    match store.load(&server.url) {
        Ok(Some(credentials)) => {
            options.trust_fingerprint = options
                .trust_fingerprint
                .or(credentials.trust_fingerprint.clone());
            options.tcp_port = options.tcp_port.or(credentials.tcp_port);
        }
        Ok(None) => return Event::NoSavedSession,
        Err(err) => {
            return Event::SignedIn(Err(account::account_text(&account::AccountError::Local(
                err,
            ))));
        }
    }
    let server = ServerEntry {
        fingerprint: options.trust_fingerprint.clone(),
        tcp_port: options.tcp_port,
        ..server
    };
    Event::SignedIn(
        account::resume(&options)
            .map(|(_, signed)| account_info(server, signed))
            .map_err(|err| account::account_text(&err)),
    )
}

pub(crate) fn lobby(
    options: &AccountOptions,
    stop: &AtomicBool,
    inbox: &mpsc::Receiver<SignalMessage>,
    notify: &Notify,
) {
    let session = || -> Result<_, String> {
        let session = account::session(options)?;
        let (identity, _) = load_identity(options.data_dir.as_deref(), options.headless)?;
        Ok((session, identity))
    };
    lobby::run(&session, stop, inbox, &mut |event| {
        if let Some(event) = lobby_ui_event(event) {
            notify(Message::Event(event));
        }
    });
}

pub(crate) fn lobby_ui_event(event: LobbyEvent) -> Option<Event> {
    Some(match event {
        LobbyEvent::Online { rtt_ms } => Event::ServerStatus {
            rtt_ms: Some(rtt_ms),
            online: true,
        },
        LobbyEvent::Offline(_) => Event::ServerStatus {
            rtt_ms: None,
            online: false,
        },
        LobbyEvent::ProtocolRejected => Event::ProtocolRejected,
        LobbyEvent::SendFailed(None) => Event::JoinRequestFailed {
            message: t!("backend-without-connection-for-ask-join").to_owned(),
        },
        LobbyEvent::SendFailed(Some(err)) => {
            tracing::warn!(error = %err, "could not ask to join");
            Event::JoinRequestFailed {
                message: t!(
                    "backend-could-not-ask-join",
                    err = t!("error-server-unreachable")
                ),
            }
        }
        LobbyEvent::Signal(message) => match message {
            SignalMessage::Invited {
                from_user,
                from_name,
                code,
            } => Event::Invited(Invitation {
                from_user,
                from_name,
                code,
            }),
            SignalMessage::Presence { user, online } => Event::Presence { user, online },
            SignalMessage::Activity { user, activity } => Event::Activity { user, activity },
            SignalMessage::OwnRooms { rooms } => Event::OwnRooms(rooms),
            SignalMessage::Avatar { user, avatar } => Event::Avatar { user, avatar },
            SignalMessage::JoinRequested {
                from_user,
                from_name,
            } => Event::JoinRequested {
                from_user,
                from_name,
            },
            SignalMessage::JoinDeclined {
                from_user,
                from_name,
            } => Event::JoinDeclined {
                from_user,
                from_name,
            },
            SignalMessage::FriendRequested {
                from_user,
                from_name,
            } => Event::FriendRequested {
                from_user,
                from_name,
            },
            SignalMessage::Error { message, .. } => Event::JoinRequestFailed { message },
            _ => return None,
        },
    })
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum VideoRequest {
    Encoding {
        codec: Option<coroom_session::codec::Codec>,
        encoder: Option<coroom_session::codec::Backend>,
        max_size: (u32, u32),
        fps: u32,
    },
}

pub(crate) fn restore_token_sink(kind: ShareKind, notify: Notify) -> Option<RestoreTokenSink> {
    Some(Box::new(move |token| {
        notify(Message::Event(Event::ShareRestoreToken(kind, token)));
    }))
}

pub(crate) fn host_source(source: SourceChoice) -> Source {
    match source {
        SourceChoice::Screen | SourceChoice::App => Source::Screen,
        SourceChoice::Synthetic => Source::Synthetic,
        SourceChoice::Nothing => Source::Nothing,
    }
}

pub(crate) fn host_video(settings: &Settings) -> coroom_session::loopback::LoopbackConfig {
    let video = &settings.video;
    let (width, height) = video.max_resolution.size();
    coroom_session::loopback::LoopbackConfig {
        width,
        height,
        fps: video.fps,
        bitrate_kbps: coroom_session::remote::UNLIMITED_KBPS,
        frames: None,
        yuv444: video.chroma_444,
        hdr: video.hdr,
    }
}

pub(crate) fn codec_preference(choice: CodecChoice) -> Option<coroom_session::codec::Codec> {
    match choice {
        CodecChoice::Auto => None,
        CodecChoice::Av1 => Some(coroom_session::codec::Codec::Av1),
        CodecChoice::Hevc => Some(coroom_session::codec::Codec::Hevc),
        CodecChoice::H264 => Some(coroom_session::codec::Codec::H264),
    }
}
