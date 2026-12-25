use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tokio::sync::mpsc;

use super::super::{
    Command, Core, MAX_RECONNECT_ATTEMPTS, RemoteConfig, SessionEvent, lock, reconnect_delay,
};
use super::FrameQueue;
use super::run::run_guest;
use crate::SessionError;
use crate::loopback::DecodeControl;
use crate::remote::Trouble;

pub(super) enum Exit {
    Closed,
    Reconnect,
}

pub(super) async fn guest_main(
    core: Arc<Core>,
    config: RemoteConfig,
    code: String,
    frames: FrameQueue,
    decode: Arc<DecodeControl>,
    mut commands: mpsc::UnboundedReceiver<Command>,
) {
    let result = loop {
        let outcome = run_guest(
            Arc::clone(&core),
            config.clone(),
            code.clone(),
            frames.clone(),
            Arc::clone(&decode),
            &mut commands,
        )
        .await;
        let err = match outcome {
            Ok(Exit::Closed) => break Ok(()),
            Ok(Exit::Reconnect) => {
                clear_link(&core);
                core.reconnect_attempts.store(1, Ordering::Release);
                core.emit(SessionEvent::Reconnecting {
                    attempt: 1,
                    of: MAX_RECONNECT_ATTEMPTS,
                    retry_in: Duration::ZERO,
                    reason: "reconnection requested".to_owned(),
                });
                continue;
            }
            Err(err) => err,
        };
        if !should_reconnect(&core, &err) {
            break Err(err);
        }
        clear_link(&core);
        let attempt = core.reconnect_attempts.fetch_add(1, Ordering::AcqRel) + 1;
        if attempt > MAX_RECONNECT_ATTEMPTS {
            core.trouble(Trouble::ReconnectGaveUp, true);
            break Err(err);
        }
        let delay = reconnect_delay(attempt);
        if attempt == 1 {
            core.trouble(Trouble::ConnectionLost, true);
        }
        core.emit(SessionEvent::Reconnecting {
            attempt,
            of: MAX_RECONNECT_ATTEMPTS,
            retry_in: delay,
            reason: err.to_string(),
        });
        tokio::select! {
            () = tokio::time::sleep(delay) => {}
            command = commands.recv() => match command {
                Some(Command::Close) | None => break Ok(()),
                Some(_) => {}
            },
        }
        if core.shared.stopping() {
            break Ok(());
        }
    };
    core.end(result.err());
}

fn should_reconnect(core: &Core, err: &SessionError) -> bool {
    matches!(err, SessionError::Network(_))
        && core.joined_once.load(Ordering::Acquire)
        && !core.removed.load(Ordering::Acquire)
        && !core.shared.stopping()
}

fn clear_link(core: &Core) {
    let mut link = lock(&core.link);
    link.path = None;
    link.connection = None;
    link.receiver = None;
    link.control = None;
    link.bulk = None;
}
