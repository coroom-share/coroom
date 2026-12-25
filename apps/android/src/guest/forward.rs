use super::*;

impl Guest {
    pub(super) fn forward(&self, events: &crossbeam_channel::Receiver<SessionEvent>, emit: &Emit) {
        let mut ended = false;
        while let Ok(event) = events.recv() {
            match &event {
                SessionEvent::Warning(_) | SessionEvent::RelayUnavailable(_) => {
                    tracing::warn!(%event, "session warning");
                }
                _ => tracing::info!(%event, "session"),
            }
            if let SessionEvent::VideoCodec { codec, .. } = &event {
                tracing::info!("video decoder: {}", decoder_line(&self.decoders, *codec));
            }
            match &event {
                SessionEvent::Connected { path, .. } | SessionEvent::Reconnected { path } => {
                    self.relayed
                        .store(*path == Path::Relayed, Ordering::Release);
                    emit(UiEvent::JoinProgress {
                        step: "path",
                        done: true,
                    });
                }
                SessionEvent::LinkProbe { .. } => emit(UiEvent::JoinProgress {
                    step: "probe",
                    done: true,
                }),
                SessionEvent::Joined { .. } => emit(UiEvent::JoinProgress {
                    step: "keys",
                    done: true,
                }),
                SessionEvent::HandoffOffered => {
                    if let Some(session) = lock(&self.session).as_ref()
                        && let Err(err) = session.reply_handoff(None)
                    {
                        tracing::warn!(error = %err, "could not decline the room offer");
                    }
                }
                _ => {}
            }
            ended |= matches!(event, SessionEvent::Ended(_));
            if !self.forward_chat(&event, emit)
                && let Some(event) = events::from_session(&event)
            {
                emit(event);
            }
        }
        if !ended {
            let error = lock(&self.session)
                .as_ref()
                .and_then(RemoteSession::end_reason)
                .map(|err| sentence::session(&err));
            emit(UiEvent::Ended { error });
        }
        self.stop.store(true, Ordering::Release);
    }
}
