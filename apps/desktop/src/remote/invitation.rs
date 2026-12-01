use super::*;

pub fn wait_for_invitation(
    identity: &Identity,
    net: &NetOptions,
    first: bool,
) -> Result<String, String> {
    let session = net.session()?;
    let names: std::collections::HashMap<u64, String> = crate::account::list_friends(&session)
        .ok()
        .map(|list| {
            list.friends
                .into_iter()
                .map(|friend| (friend.id, friend.display_name))
                .collect()
        })
        .unwrap_or_default();
    let lines = if first { None } else { Some(stdin_lines()) };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .map_err(|err| format!("could not start the network: {err}"))?;
    runtime.block_on(async {
        let endpoint = Endpoint::bind(identity, None, EndpointOptions::default())
            .map_err(|err| err.to_string())?;
        let mut signal = SignalClient::connect(
            &session.credentials.server,
            &session.credentials.token,
            &endpoint,
            &session.trust,
        )
        .await
        .map_err(|err| err.to_string())?;
        eprintln!(
            "Waiting for invitations from your friends as {} (Ctrl+C to leave; `ask NAME` asks to join a friend's open room)…",
            session.credentials.username
        );
        let mut invitations: Vec<String> = Vec::new();
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        let chosen = loop {
            tokio::select! {
                event = signal.next_event() => match event {
                    Ok(Some(SignalMessage::Invited { from_name, code, .. })) => {
                        invitations.push(code.clone());
                        if first {
                            eprintln!("{from_name} invites you to room {code}: joining.");
                            break Ok(code);
                        }
                        eprintln!(
                            "[{}] {from_name} invites you to room {code}. Type {} and press Enter to join (Enter alone: the latest).",
                            invitations.len(),
                            invitations.len()
                        );
                    }
                    Ok(Some(SignalMessage::Presence { user, online })) => {
                        let name = names.get(&user).cloned().unwrap_or_else(|| format!("user {user}"));
                        eprintln!("{name} {}.", if online { "is online" } else { "is no longer online" });
                    }
                    Ok(Some(SignalMessage::Activity { user, activity })) => {
                        let name = names.get(&user).cloned().unwrap_or_else(|| format!("user {user}"));
                        eprintln!("{name} {}.", match activity {
                            Activity::Idle => "is available",
                            Activity::Hosting => "has a room open",
                            Activity::Playing => "is playing in a room",
                        });
                    }
                    Ok(Some(SignalMessage::JoinDeclined { from_name, .. })) => {
                        eprintln!("{from_name} cannot let you in now.");
                    }
                    Ok(Some(SignalMessage::Error { message, .. })) => {
                        eprintln!("Warning: the server says: {message}");
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => break Err("the server closed the signaling".to_owned()),
                    Err(err) => break Err(err.to_string()),
                },
                _ = tick.tick() => {
                    let Some(lines) = &lines else { continue };
                    while let Ok(line) = lines.try_recv() {
                        if let Some(who) = line.trim().strip_prefix("ask ") {
                            let who = who.trim();
                            match names.iter().find(|(_, name)| name.eq_ignore_ascii_case(who)) {
                                Some((&to_user, name)) => {
                                    match signal.send(&SignalMessage::JoinRequest { to_user }).await {
                                        Ok(()) => eprintln!("You asked {name} to let you in."),
                                        Err(err) => eprintln!("Could not ask to join: {err}"),
                                    }
                                }
                                None => eprintln!("You have no friend called '{who}'."),
                            }
                            continue;
                        }
                        if invitations.is_empty() {
                            eprintln!("No invitations yet.");
                            continue;
                        }
                        let pick = if line.trim().is_empty() {
                            Some(invitations.len())
                        } else {
                            line.trim().parse::<usize>().ok()
                        };
                        match pick.and_then(|n| invitations.get(n.wrapping_sub(1))) {
                            Some(code) => {
                                let code = code.clone();
                                signal.close();
                                endpoint.close();
                                return Ok(code);
                            }
                            None => eprintln!("Type the number of an invitation in the list."),
                        }
                    }
                }
            }
        };
        signal.close();
        endpoint.close();
        chosen
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    Refused(coroom_session::remote::JoinFailure),
    Other(String),
}

impl From<String> for JoinError {
    fn from(text: String) -> Self {
        JoinError::Other(text)
    }
}

impl std::fmt::Display for JoinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JoinError::Refused(failure) => write!(f, "could not join the room: {failure}"),
            JoinError::Other(text) => f.write_str(text),
        }
    }
}

pub fn start_guest(
    identity: Identity,
    options: &JoinOptions,
    sink: Box<dyn FrameSink>,
    output: DecodeOutput,
) -> Result<RemoteSession, JoinError> {
    let mut config = remote_config(&options.net)?;
    config.accept_yuv444 = options.yuv444;
    config.accept_hdr = options.hdr;
    let software = options.decoder == Some(coroom_session::codec::DecoderBackend::Software);
    let decoders = DecoderSet::probe()
        .only_backend(options.decoder.filter(|_| !software))
        .with_output(output);
    if decoders.is_empty() {
        tracing::warn!(decoder = ?options.decoder, "no decoder");
        return Err(
            "this computer does not have that decoder; see `coroom doctor`"
                .to_owned()
                .into(),
        );
    }
    let available: Vec<String> = decoders
        .available()
        .iter()
        .map(|(codec, backend)| format!("{codec}/{backend}"))
        .collect();
    tracing::info!(
        decoder = ?options.decoder,
        decoders = ?available,
        "guest decoders"
    );
    let mut session = RemoteSession::guest(
        identity,
        config,
        &options.code,
        decoders,
        sink,
        options.frames,
        Arc::new(LatencyLedger::new()),
    );
    if let Some(audio) = guest_audio(&options.audio, options.net.headless) {
        session = session.with_guest_audio(audio);
    }
    session.set_software_decoder(software);
    session.start().map_err(|err| match err {
        coroom_session::SessionError::Join(failure) => JoinError::Refused(failure),
        other => JoinError::Other(format!("could not join the room: {other}")),
    })?;
    Ok(session)
}
