use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use coroom_session::capture::synthetic::SyntheticCapturer;
use coroom_session::codec::{DecoderSet, EncoderSet};
use coroom_session::latency::LatencyLedger;
use coroom_session::loopback::{LoopbackConfig, NullSink};
use coroom_session::remote::{CHAT_RATE_WINDOW, ChatError, ChatLine, RemoteSession, SessionEvent};
use coroom_session::{GuestId, Session, SessionError};
use crossbeam_channel::Receiver;

use crate::common::Account;

pub const LIMIT: Duration = Duration::from_secs(20);

pub const HISTORY: usize = 50;

static SERIAL: Mutex<()> = Mutex::new(());

pub fn serial() -> MutexGuard<'static, ()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    SERIAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn host(account: Account) -> RemoteSession {
    let mut session = RemoteSession::host(
        account.identity,
        account.config,
        Box::new(SyntheticCapturer::new(320, 180, 15)),
        EncoderSet::openh264(),
        LoopbackConfig {
            width: 320,
            height: 180,
            fps: 15,
            bitrate_kbps: 500,
            frames: None,
            yuv444: false,
            hdr: false,
        },
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("host start");
    session
}

pub fn guest(account: Account, code: &str) -> RemoteSession {
    let mut session = RemoteSession::guest(
        account.identity,
        account.config,
        code,
        DecoderSet::openh264(),
        Box::new(NullSink),
        None,
        Arc::new(LatencyLedger::new()),
    );
    session.start().expect("guest start");
    session
}

pub fn room_code(host: &RemoteSession) -> String {
    let deadline = Instant::now() + LIMIT;
    loop {
        assert!(
            !host.is_finished(),
            "the host finished: {:?}",
            host.end_reason()
        );
        if let Some(code) = host.room_code() {
            return code;
        }
        assert!(Instant::now() < deadline, "the room was not created");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

pub fn wait_event<T>(
    events: &Receiver<SessionEvent>,
    what: &str,
    mut pick: impl FnMut(SessionEvent) -> Option<T>,
) -> T {
    let deadline = Instant::now() + LIMIT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "timed out waiting for: {what}");
        if let Ok(event) = events.recv_timeout(left.min(Duration::from_millis(100)))
            && let Some(found) = pick(event)
        {
            return found;
        }
    }
}

pub fn chat_messages(events: &Receiver<SessionEvent>, count: usize) -> Vec<ChatLine> {
    let mut out = Vec::with_capacity(count);
    while out.len() < count {
        let what = format!("{} of {count} chat messages", out.len() + 1);
        out.push(wait_event(events, &what, |event| match event {
            SessionEvent::ChatMessage(line) => Some(line),
            _ => None,
        }));
    }
    out
}

pub fn chat_history(events: &Receiver<SessionEvent>) -> Vec<ChatLine> {
    wait_event(events, "the chat history", |event| match event {
        SessionEvent::ChatHistory { messages } => Some(messages),
        _ => None,
    })
}

pub fn texts(lines: &[ChatLine]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

pub fn guest_id(host: &RemoteSession, name: &str) -> GuestId {
    host.guests()
        .into_iter()
        .find(|status| status.name == name)
        .map(|status| status.guest)
        .unwrap_or_else(|| panic!("{name} is not in the room"))
}

pub fn send_when_allowed(session: &RemoteSession, text: &str) {
    let deadline = Instant::now() + CHAT_RATE_WINDOW * 3;
    loop {
        match session.send_chat(text) {
            Ok(()) => return,
            Err(SessionError::Chat(reason @ ChatError::TooFast { .. })) => {
                assert!(
                    Instant::now() < deadline,
                    "the rate limit does not clear: {reason}"
                );
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(err) => panic!("could not send {text:?}: {err}"),
        }
    }
}
