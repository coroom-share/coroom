use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_transport::crypto::chat::{ChatKey, ChatKind};
use coroom_transport::proto::control::{ChatImage, SealedChat};
use coroom_transport::quic::ControlSender;

use super::super::{Core, lock};
use super::ChatError;
use super::wire::Opened;

pub(crate) fn install_guest_key(core: &Core, key: ChatKey, forget_older: bool) {
    let host_leaf = core.host_leaf.load(Ordering::Acquire);
    let host_name = lock(&core.link).host_name.clone();
    let opened = {
        let mut chat = lock(&core.chat);
        if let Err(err) = chat.install(key, forget_older) {
            tracing::debug!(%err, "chat key not installed");
            return;
        }
        chat.flush_pending(host_leaf, &host_name, Instant::now())
    };
    for result in opened {
        match result {
            Ok(opened) => deliver(core, opened),
            Err(err) => tracing::debug!(%err, "chat message dropped"),
        }
    }
}

pub(crate) fn on_host_message(core: &Core, kind: ChatKind, sealed: &SealedChat) {
    let host_leaf = core.host_leaf.load(Ordering::Acquire);
    let host_name = lock(&core.link).host_name.clone();
    let opened =
        lock(&core.chat).open_from_host(kind, sealed, host_leaf, &host_name, Instant::now());
    match opened {
        Ok(Some(opened)) => deliver(core, opened),
        Ok(None) => tracing::debug!(
            epoch = sealed.epoch,
            "chat message from an epoch not installed yet; kept"
        ),
        Err(err) => tracing::debug!(%err, "chat message from the host dropped"),
    }
}

fn deliver(core: &Core, opened: Opened) {
    let (ids, history) = match &opened {
        Opened::Message(line) => (line.image.iter().map(|image| image.id.0).collect(), false),
        Opened::History(lines) => (
            lines
                .iter()
                .filter_map(|line| line.image.as_ref().map(|image| image.id.0))
                .collect::<Vec<_>>(),
            true,
        ),
        Opened::Clear => {
            core.forget_images();
            (Vec::new(), false)
        }
    };
    core.emit(opened.into_event());
    core.learn_images(&ids, history);
}

pub(crate) fn send_own(
    core: &Core,
    control: &ControlSender,
    own_leaf: u32,
    text: &str,
    image: Option<ChatImage>,
) -> Result<(), ChatError> {
    let mut chat = lock(&core.chat);
    let message = chat.seal_own_with(own_leaf, text, image, Instant::now())?;
    control
        .send(&message)
        .map_err(|err| ChatError::Failed(err.to_string()))
}
