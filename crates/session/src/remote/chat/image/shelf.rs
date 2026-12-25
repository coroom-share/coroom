use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use super::{CHAT_IMAGE_AUTO_HISTORY, CHAT_IMAGE_STORE, ChatImageFailure, ChatImageState, ImageId};

pub(crate) type Changes = Vec<(ImageId, ChatImageState)>;

#[derive(Default)]
pub(crate) struct Shelf {
    wanted: BTreeSet<ImageId>,
    states: BTreeMap<ImageId, ChatImageState>,
    store: BTreeMap<ImageId, Arc<Vec<u8>>>,
    order: VecDeque<ImageId>,
    bytes: usize,
    queue: VecDeque<ImageId>,
    active: Option<ImageId>,
    outgoing: BTreeMap<ImageId, Arc<Vec<u8>>>,
}

impl Shelf {
    pub(crate) fn sending(&mut self, id: ImageId, plain: Arc<Vec<u8>>) -> ChatImageState {
        let state = ChatImageState::Sending {
            sent: 0,
            total: plain.len() as u32,
        };
        self.outgoing.insert(id, plain);
        self.states.insert(id, state);
        state
    }

    pub(crate) fn sent(&mut self, id: ImageId, sent: u32) -> Option<ChatImageState> {
        let total = self.outgoing.get(&id)?.len() as u32;
        let state = ChatImageState::Sending {
            sent: sent.min(total),
            total,
        };
        self.states.insert(id, state);
        Some(state)
    }

    pub(crate) fn is_outgoing(&self, id: &ImageId) -> bool {
        self.outgoing.contains_key(id)
    }

    pub(crate) fn drop_outgoing(&mut self, id: ImageId, failed: bool) -> Option<ChatImageState> {
        self.outgoing.remove(&id)?;
        self.states.remove(&id);
        let state = ChatImageState::Failed(ChatImageFailure::Send);
        if failed {
            self.states.insert(id, state);
        }
        failed.then_some(state)
    }

    fn put(&mut self, id: ImageId, plain: Arc<Vec<u8>>) -> Changes {
        let mut changes = vec![(id, ChatImageState::Ready)];
        self.states.insert(id, ChatImageState::Ready);
        if self.store.contains_key(&id) {
            return changes;
        }
        self.bytes += plain.len();
        self.order.push_back(id);
        self.store.insert(id, plain);
        while self.bytes > CHAT_IMAGE_STORE && self.order.len() > 1 {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(dropped) = self.store.remove(&oldest) {
                self.bytes -= dropped.len();
            }
            self.states.remove(&oldest);
            changes.push((oldest, ChatImageState::Waiting));
        }
        changes
    }

    fn held(&mut self, id: ImageId) -> Option<Changes> {
        if let Some(plain) = self.outgoing.remove(&id) {
            return Some(self.put(id, plain));
        }
        self.store
            .contains_key(&id)
            .then(|| vec![(id, ChatImageState::Ready)])
    }

    pub(crate) fn learn(&mut self, id: ImageId) -> Changes {
        self.wanted.insert(id);
        if let Some(changes) = self.held(id) {
            return changes;
        }
        if self.active != Some(id) && !self.queue.contains(&id) {
            self.queue.push_back(id);
        }
        Vec::new()
    }

    pub(crate) fn learn_history(&mut self, ids: &[ImageId]) -> Changes {
        self.keep_only(&ids.iter().copied().collect());
        let mut changes = Vec::new();
        let automatic = ids.len().saturating_sub(CHAT_IMAGE_AUTO_HISTORY);
        for (index, id) in ids.iter().enumerate().rev() {
            self.wanted.insert(*id);
            if let Some(held) = self.held(*id) {
                changes.extend(held);
            } else if index >= automatic && self.active != Some(*id) && !self.queue.contains(id) {
                self.queue.push_back(*id);
            }
        }
        changes
    }

    pub(crate) fn request(&mut self, id: ImageId) -> bool {
        let busy = self.active == Some(id) || self.store.contains_key(&id);
        if busy || self.outgoing.contains_key(&id) || !self.wanted.contains(&id) {
            return false;
        }
        self.queue.retain(|queued| *queued != id);
        self.queue.push_front(id);
        self.states.remove(&id);
        true
    }

    pub(crate) fn next(&mut self) -> Option<ImageId> {
        while let Some(id) = self.queue.pop_front() {
            if self.wanted.contains(&id) && !self.store.contains_key(&id) {
                self.active = Some(id);
                return Some(id);
            }
        }
        None
    }

    pub(crate) fn fetching(&mut self, id: ImageId, received: u32, total: u32) -> ChatImageState {
        let state = ChatImageState::Fetching { received, total };
        self.states.insert(id, state);
        state
    }

    pub(crate) fn fetched(&mut self, id: ImageId, plain: Vec<u8>) -> Changes {
        self.active.take_if(|active| *active == id);
        if !self.wanted.contains(&id) {
            self.states.remove(&id);
            return Vec::new();
        }
        self.put(id, Arc::new(plain))
    }

    pub(crate) fn failed(&mut self, id: ImageId, state: ChatImageState) -> Changes {
        self.active.take_if(|active| *active == id);
        if !self.wanted.contains(&id) {
            self.states.remove(&id);
            return Vec::new();
        }
        self.states.insert(id, state);
        vec![(id, state)]
    }

    pub(crate) fn interrupted(&mut self) {
        if let Some(id) = self.active.take() {
            self.states.remove(&id);
            self.queue.push_front(id);
        }
    }

    pub(crate) fn get(&self, id: &ImageId) -> Option<Arc<Vec<u8>>> {
        self.store
            .get(id)
            .or_else(|| self.outgoing.get(id))
            .cloned()
    }

    pub(crate) fn state(&self, id: &ImageId) -> Option<ChatImageState> {
        self.states
            .get(id)
            .copied()
            .or_else(|| self.wanted.contains(id).then_some(ChatImageState::Waiting))
    }

    fn keep_only(&mut self, kept: &BTreeSet<ImageId>) {
        self.wanted.retain(|id| kept.contains(id));
        self.states
            .retain(|id, _| kept.contains(id) || self.outgoing.contains_key(id));
        self.queue.retain(|id| kept.contains(id));
        self.order.retain(|id| kept.contains(id));
        self.store.retain(|id, _| kept.contains(id));
        self.bytes = self.store.values().map(|plain| plain.len()).sum();
    }

    pub(crate) fn clear(&mut self) {
        self.keep_only(&BTreeSet::new());
    }
}
