use super::*;

pub(crate) type Shared = Arc<Mutex<Live<RemoteSession>>>;

pub(crate) struct Live<T> {
    pub(crate) inner: Option<T>,
}

pub(crate) static LIVE: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

impl<T> Live<T> {
    pub(crate) fn new(inner: T) -> Self {
        *lock(&LIVE.0) += 1;
        Self { inner: Some(inner) }
    }
}

pub(crate) fn wait_live_released(wait: Duration) -> bool {
    let (count, released) = &LIVE;
    let guard = lock(count);
    let (guard, _) = released
        .wait_timeout_while(guard, wait, |live| *live > 0)
        .unwrap_or_else(PoisonError::into_inner);
    *guard == 0
}

impl<T> std::ops::Deref for Live<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.inner.as_ref().expect("Live emptied before its drop")
    }
}

impl<T> std::ops::DerefMut for Live<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.inner.as_mut().expect("Live emptied before its drop")
    }
}

impl<T> Drop for Live<T> {
    fn drop(&mut self) {
        drop(self.inner.take());
        let (count, released) = &LIVE;
        let mut live = lock(count);
        *live = live.saturating_sub(1);
        released.notify_all();
    }
}

pub(crate) fn close_detached(session: Shared) {
    let spawned = thread::Builder::new()
        .name("coroom-cerrar".into())
        .spawn(move || lock(&session).close());
    if let Err(err) = spawned {
        tracing::warn!(error = %err, "could not close the session separately");
    }
}

pub(crate) fn close_within<T: Send + 'static>(
    wait: Duration,
    job: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = thread::Builder::new()
        .name("coroom-cerrar".into())
        .spawn(move || {
            let _ = tx.send(job());
        });
    if spawned.is_err() {
        return None;
    }
    let result = rx.recv_timeout(wait).ok();
    if result.is_none() {
        tracing::warn!(segundos = wait.as_secs(), "a session did not close in time");
    }
    result
}

pub(crate) const HANDOVER_WAIT: Duration = Duration::from_secs(10);

pub(crate) fn poll_host_guests(
    session: std::sync::Weak<Mutex<Live<RemoteSession>>>,
    notify: Notify,
) {
    let spawned = thread::Builder::new()
        .name("coroom-invitados".into())
        .spawn(move || {
            while let Some(session) = session.upgrade() {
                let (finished, guests, audio) = {
                    let session = lock(&session);
                    (session.is_finished(), session.guests(), session.audio())
                };
                drop(session);
                if finished {
                    return;
                }
                let mut talkers = audio.talkers();
                if audio.speaking() && !talkers.contains(&0) {
                    talkers.insert(0, 0);
                }
                let voice = HostVoice {
                    enabled: audio.voice_enabled(),
                    mic_muted: audio.mic_muted(),
                    talkers,
                };
                notify(Message::Event(Event::HostGuests(guests, voice)));
                thread::sleep(HOST_STATUS_PERIOD);
            }
        });
    if let Err(err) = spawned {
        tracing::warn!(error = %err, "no guest status");
    }
}
