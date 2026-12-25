use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;
use tokio::task::AbortHandle;

use super::{ChatImageId, ChatImageState, ImageId, Shelf, Turns, Vault};
use crate::remote::{Core, SessionEvent, lock};

#[derive(Default)]
pub(crate) struct Images {
    pub(crate) shelf: Mutex<Shelf>,
    pub(crate) vault: Mutex<Vault>,
    pub(crate) wake: Notify,
    pub(crate) echoed: Notify,
    pub(crate) stale: Notify,
    pub(crate) turns: Arc<Turns>,
    pub(crate) uploads: Mutex<BTreeMap<ImageId, Outgoing>>,
}

pub(crate) struct Outgoing {
    pub(crate) task: AbortHandle,
    pub(crate) left: bool,
}

impl Core {
    pub(crate) fn image_states(
        &self,
        changes: impl IntoIterator<Item = (ImageId, ChatImageState)>,
    ) {
        for (id, state) in changes {
            self.emit(SessionEvent::ChatImage {
                id: ChatImageId(id),
                state,
            });
        }
    }

    pub(crate) fn learn_images(&self, ids: &[ImageId], history: bool) {
        if ids.is_empty() && !history {
            return;
        }
        let changes = {
            let mut shelf = lock(&self.images.shelf);
            if history {
                shelf.learn_history(ids)
            } else {
                ids.iter().flat_map(|id| shelf.learn(*id)).collect()
            }
        };
        self.image_states(changes);
        self.images.echoed.notify_waiters();
        if history {
            self.images.stale.notify_waiters();
        }
        self.images.wake.notify_one();
    }

    pub(crate) fn forget_images(&self) {
        lock(&self.images.shelf).clear();
        lock(&self.images.vault).clear();
        self.images.stale.notify_waiters();
    }
}
