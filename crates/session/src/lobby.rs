use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use coroom_transport::crypto::Identity;
use coroom_transport::proto::signal::SignalMessage;
use coroom_transport::{Endpoint, EndpointOptions, SignalClient};

use crate::account::Session;

pub const SERVER_STATUS_EVERY: Duration = Duration::from_secs(5);

pub const RETRY: Duration = Duration::from_secs(5);

const TICK: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq)]
pub enum LobbyEvent {
    Online { rtt_ms: f64 },
    Offline(String),
    Signal(SignalMessage),
    SendFailed(Option<String>),
    ProtocolRejected,
}

pub fn run(
    session: &dyn Fn() -> Result<(Session, Identity), String>,
    stop: &AtomicBool,
    outbox: &mpsc::Receiver<SignalMessage>,
    on_event: &mut dyn FnMut(LobbyEvent),
) {
    while !stop.load(Ordering::Acquire) {
        let result = session()
            .and_then(|(session, identity)| run_once(&session, &identity, stop, outbox, on_event));
        if let Err(err) = result {
            tracing::debug!(error = %err, "lobby");
            if !stop.load(Ordering::Acquire) {
                on_event(LobbyEvent::Offline(err));
            }
        }
        let deadline = std::time::Instant::now() + RETRY;
        while std::time::Instant::now() < deadline {
            if stop.load(Ordering::Acquire) {
                return;
            }
            while outbox.try_recv().is_ok() {
                on_event(LobbyEvent::SendFailed(None));
            }
            std::thread::sleep(TICK);
        }
    }
}

pub fn run_once(
    session: &Session,
    identity: &Identity,
    stop: &AtomicBool,
    outbox: &mpsc::Receiver<SignalMessage>,
    on_event: &mut dyn FnMut(LobbyEvent),
) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())?;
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
        .map_err(|err| {
            if crate::update::is_protocol_rejection(&err) {
                on_event(LobbyEvent::ProtocolRejected);
            }
            err.to_string()
        })?;
        let mut tick = tokio::time::interval(TICK);
        let mut status_tick = tokio::time::interval(SERVER_STATUS_EVERY);
        let result = loop {
            tokio::select! {
                _ = status_tick.tick() => {
                    on_event(LobbyEvent::Online { rtt_ms: signal.rtt().as_secs_f64() * 1000.0 });
                }
                event = signal.next_event() => match event {
                    Ok(Some(message)) => on_event(LobbyEvent::Signal(message)),
                    Ok(None) => break Err("the server closed the signaling channel".to_owned()),
                    Err(err) => break Err(err.to_string()),
                },
                _ = tick.tick() => {
                    let stopping = stop.load(Ordering::Acquire);
                    while let Ok(message) = outbox.try_recv() {
                        if let Err(err) = signal.send(&message).await {
                            on_event(LobbyEvent::SendFailed(Some(err.to_string())));
                        }
                    }
                    if stopping {
                        break Ok(());
                    }
                }
            }
        };
        signal.close();
        endpoint.close();
        result
    })
}
