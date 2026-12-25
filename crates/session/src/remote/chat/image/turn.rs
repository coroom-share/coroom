use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

use super::ImageId;
use crate::remote::lock;

#[derive(Default)]
pub(crate) struct Turns {
    waiting: Mutex<VecDeque<ImageId>>,
    moved: Notify,
}

pub(crate) struct Turn {
    turns: Arc<Turns>,
    id: ImageId,
}

impl Turns {
    pub(crate) fn take(self: &Arc<Self>, id: ImageId) -> Turn {
        lock(&self.waiting).push_back(id);
        Turn {
            turns: Arc::clone(self),
            id,
        }
    }
}

impl Turn {
    pub(crate) async fn come(&self) {
        loop {
            let moved = self.turns.moved.notified();
            if lock(&self.turns.waiting).front() == Some(&self.id) {
                return;
            }
            moved.await;
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        lock(&self.turns.waiting).retain(|id| *id != self.id);
        self.turns.moved.notify_waiters();
    }
}
