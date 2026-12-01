use super::*;

pub(crate) fn stats(summary: LatencySummary, controls: &GuestControls, feed: &VideoFeed) -> Stats {
    let audio = &controls.audio;
    Stats {
        summary,
        allowed: controls.input.allowed(),
        mic_muted: audio.mic_muted(),
        game_muted: audio.game_muted(),
        voice: audio.voice_enabled() && audio.voice_allowed(),
        speaking: audio.speaking(),
        audio_status: audio.status_label(),
        window_copies: feed.cpu_copies(),
    }
}

pub(crate) fn forward_events(
    events: crossbeam_channel::Receiver<SessionEvent>,
    notify: &Notify,
    each: fn(SessionEvent) -> Event,
    session: &Mutex<Live<RemoteSession>>,
    role: &'static str,
) -> Option<SessionError> {
    let mut reason = None;
    while let Ok(event) = events.recv() {
        match &event {
            SessionEvent::Warning(_) | SessionEvent::RelayUnavailable(_) => {
                tracing::warn!(role, %event, "session warning");
            }
            _ => tracing::info!(role, %event, "session event"),
        }
        if let SessionEvent::Ended(ended) = event {
            reason = ended;
            break;
        }
        if let Some(shared) = lobby_event(&event) {
            notify(Message::Event(shared));
            continue;
        }
        notify(Message::Event(each(event)));
    }
    reason.or_else(|| {
        let session = match session.try_lock() {
            Ok(session) => session,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        session.end_reason()
    })
}

pub(crate) fn lobby_event(event: &SessionEvent) -> Option<Event> {
    Some(match event {
        SessionEvent::Presence { user, online } => Event::Presence {
            user: *user,
            online: *online,
        },
        SessionEvent::Activity { user, activity } => Event::Activity {
            user: *user,
            activity: *activity,
        },
        SessionEvent::OwnRooms(rooms) => Event::OwnRooms(rooms.clone()),
        SessionEvent::Avatar { user, avatar } => Event::Avatar {
            user: *user,
            avatar: *avatar,
        },
        SessionEvent::JoinRequested {
            from_user,
            from_name,
        } => Event::JoinRequested {
            from_user: *from_user,
            from_name: from_name.clone(),
        },
        SessionEvent::JoinDeclined {
            from_user,
            from_name,
        } => Event::JoinDeclined {
            from_user: *from_user,
            from_name: from_name.clone(),
        },
        SessionEvent::FriendRequested {
            from_user,
            from_name,
        } => Event::FriendRequested {
            from_user: *from_user,
            from_name: from_name.clone(),
        },
        SessionEvent::Invited {
            from_user,
            from_name,
            code,
        } => Event::Invited(Invitation {
            from_user: *from_user,
            from_name: from_name.clone(),
            code: code.clone(),
        }),
        _ => return None,
    })
}

pub(crate) fn spawn_job(
    notify: Notify,
    name: &str,
    on_panic: fn(String) -> Event,
    job: impl FnOnce(Notify) + Send + 'static,
) -> Option<thread::JoinHandle<()>> {
    let task = name.to_owned();
    let inner = Arc::clone(&notify);
    let spawned = thread::Builder::new()
        .name(format!("coroom-{name}"))
        .spawn(move || {
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| job(Arc::clone(&inner)))) {
                let err = panic_message(panic.as_ref());
                tracing::error!(task, error = %err, "a job panicked");
                inner(Message::Event(on_panic(t!(
                    "backend-failure-internal",
                    task = task,
                    path = super::log_path()
                ))));
            }
        });
    match spawned {
        Ok(handle) => Some(handle),
        Err(err) => {
            tracing::error!(task = name, error = %err, "could not start a job");
            notify(Message::Event(Event::Failed(t!(
                "backend-could-not-start-task",
                path = super::log_path()
            ))));
            None
        }
    }
}

pub(crate) fn desktop_notification(id: &str, title: &str, body: &str) {
    #[cfg(target_os = "linux")]
    {
        use ashpd::desktop::notification::{Notification, NotificationProxy, Priority};
        let sent = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| err.to_string())
            .and_then(|runtime| {
                runtime.block_on(async {
                    let send = async {
                        let proxy = NotificationProxy::new()
                            .await
                            .map_err(|err| err.to_string())?;
                        proxy
                            .add_notification(
                                id,
                                Notification::new(title)
                                    .body(body)
                                    .priority(Priority::Normal),
                            )
                            .await
                            .map_err(|err| err.to_string())
                    };
                    tokio::time::timeout(Duration::from_secs(5), send)
                        .await
                        .map_err(|elapsed| elapsed.to_string())?
                })
            });
        if let Err(err) = sent {
            tracing::debug!(error = %err, "no desktop notification");
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (id, title, body);
        tracing::debug!("desktop notification: not available on this system yet");
    }
}

pub(crate) fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "?".to_owned())
}

pub(crate) fn take_if<T>(slot: &Mutex<Option<T>>, is_mine: impl FnOnce(&T) -> bool) -> Option<T> {
    let mut slot = lock(slot);
    if slot.as_ref().is_some_and(is_mine) {
        slot.take()
    } else {
        None
    }
}
