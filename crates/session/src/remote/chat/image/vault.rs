use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::Instant;

use coroom_transport::crypto::chat::open_image;
use coroom_transport::proto::blob::BlobRefusal;
use zeroize::Zeroizing;

use super::{CHAT_IMAGE_HOST_STORE, CHAT_IMAGE_UPLOAD_EXPIRY, CHAT_IMAGE_UPLOADS_WAITING, ImageId};

struct Stored {
    sealed: Arc<Vec<u8>>,
    key: Zeroizing<[u8; 32]>,
}

#[derive(Default)]
pub(crate) struct Vault {
    arriving: BTreeSet<(u32, ImageId)>,
    waiting: BTreeMap<(u32, ImageId), (Arc<Vec<u8>>, Instant)>,
    stored: BTreeMap<ImageId, Stored>,
    order: VecDeque<ImageId>,
    bytes: usize,
}

impl Vault {
    fn expire(&mut self, now: Instant) {
        self.waiting
            .retain(|_, (_, at)| *at + CHAT_IMAGE_UPLOAD_EXPIRY > now);
    }

    fn taken(&self, id: &ImageId) -> bool {
        self.stored.contains_key(id)
            || self.arriving.iter().any(|(_, other)| other == id)
            || self.waiting.keys().any(|(_, other)| other == id)
    }

    pub(crate) fn admit(
        &mut self,
        guest: u32,
        id: ImageId,
        now: Instant,
    ) -> Result<(), BlobRefusal> {
        self.expire(now);
        if self.taken(&id) {
            return Err(BlobRefusal::Duplicate);
        }
        let own = |key: &&(u32, ImageId)| key.0 == guest;
        let uploads =
            self.arriving.iter().filter(own).count() + self.waiting.keys().filter(own).count();
        if uploads >= CHAT_IMAGE_UPLOADS_WAITING {
            return Err(BlobRefusal::Full);
        }
        self.arriving.insert((guest, id));
        Ok(())
    }

    pub(crate) fn abandon(&mut self, guest: u32, id: ImageId) {
        self.arriving.remove(&(guest, id));
    }

    pub(crate) fn hold(&mut self, guest: u32, id: ImageId, sealed: Arc<Vec<u8>>, now: Instant) {
        if self.arriving.remove(&(guest, id)) {
            self.waiting.insert((guest, id), (sealed, now));
        }
    }

    pub(crate) fn claim(&mut self, guest: u32, id: ImageId) -> Option<Arc<Vec<u8>>> {
        self.waiting.remove(&(guest, id)).map(|(sealed, _)| sealed)
    }

    pub(crate) fn keep(
        &mut self,
        id: ImageId,
        key: [u8; 32],
        sealed: Arc<Vec<u8>>,
    ) -> Vec<ImageId> {
        let mut dropped = Vec::new();
        if self.stored.contains_key(&id) {
            return dropped;
        }
        self.bytes += sealed.len();
        self.order.push_back(id);
        self.stored.insert(
            id,
            Stored {
                sealed,
                key: Zeroizing::new(key),
            },
        );
        while self.bytes > CHAT_IMAGE_HOST_STORE && self.order.len() > 1 {
            if let Some(oldest) = self.order.pop_front() {
                self.drop_stored(&oldest);
                dropped.push(oldest);
            }
        }
        dropped
    }

    pub(crate) fn has(&self, id: &ImageId) -> bool {
        self.stored.contains_key(id)
    }

    fn drop_stored(&mut self, id: &ImageId) {
        if let Some(stored) = self.stored.remove(id) {
            self.bytes -= stored.sealed.len();
        }
    }

    pub(crate) fn sealed(&self, id: &ImageId) -> Option<Arc<Vec<u8>>> {
        self.stored.get(id).map(|stored| Arc::clone(&stored.sealed))
    }

    pub(crate) fn open(&self, id: &ImageId) -> Option<Vec<u8>> {
        let stored = self.stored.get(id)?;
        open_image(&stored.key, id, &stored.sealed).ok()
    }

    pub(crate) fn keep_only(&mut self, ids: &BTreeSet<ImageId>) -> Vec<ImageId> {
        let gone: Vec<ImageId> = self
            .order
            .iter()
            .filter(|id| !ids.contains(*id))
            .copied()
            .collect();
        for id in &gone {
            self.drop_stored(id);
        }
        self.order.retain(|id| ids.contains(id));
        gone
    }

    pub(crate) fn clear(&mut self) {
        self.stored.clear();
        self.order.clear();
        self.bytes = 0;
    }

    pub(crate) fn forget_guest(&mut self, guest: u32) {
        self.arriving.retain(|(owner, _)| *owner != guest);
        self.waiting.retain(|(owner, _), _| *owner != guest);
    }

    #[cfg(test)]
    pub(crate) fn stored_bytes(&self) -> usize {
        self.bytes
    }
}
