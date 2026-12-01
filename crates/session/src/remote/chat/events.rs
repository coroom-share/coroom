use std::sync::atomic::Ordering;
use std::time::Instant;

use coroom_transport::crypto::chat::{ChatKey, ChatKind};
use coroom_transport::proto::control::SealedChat;

use super::super::{Core, lock};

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
            Ok(opened) => core.emit(opened.into_event()),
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
        Ok(Some(opened)) => core.emit(opened.into_event()),
        Ok(None) => tracing::debug!(
            epoch = sealed.epoch,
            "chat message from an epoch not installed yet; kept"
        ),
        Err(err) => tracing::debug!(%err, "chat message from the host dropped"),
    }
}
