use std::sync::Arc;

use super::super::{ChatImageFailure, ChatImageState, ImageId};
use super::Shelf;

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

    pub(crate) fn forget_own(&mut self, id: ImageId) -> bool {
        let failed = ChatImageState::Failed(ChatImageFailure::Send);
        let unsent = self.states.get(&id) == Some(&failed) && !self.wanted.contains(&id);
        if self.outgoing.remove(&id).is_none() && !unsent {
            return false;
        }
        self.states.remove(&id);
        true
    }
}
