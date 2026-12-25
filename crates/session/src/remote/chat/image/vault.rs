use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::Instant;

use coroom_transport::proto::blob::{BLOB_MAX_LEN, BlobRefusal};
use zeroize::Zeroizing;

use super::{CHAT_IMAGE_HOST_STORE, CHAT_IMAGE_UPLOAD_EXPIRY, CHAT_IMAGE_UPLOADS_WAITING, ImageId};

#[derive(Clone)]
pub(crate) struct Stored {
    pub(crate) sealed: Arc<Vec<u8>>,
    pub(crate) key: Zeroizing<[u8; 32]>,
}

struct Held {
    sealed: Arc<Vec<u8>>,
    at: Instant,
}

#[derive(Default)]
pub(crate) struct Vault {
    arriving: BTreeSet<(u32, ImageId)>,
    waiting: BTreeMap<(u32, ImageId), Held>,
    stored: BTreeMap<ImageId, Stored>,
    order: VecDeque<ImageId>,
    used: BTreeSet<ImageId>,
    bytes: usize,
}

impl Vault {
    pub(crate) fn expire(&mut self, now: Instant) {
        self.waiting
            .retain(|_, held| held.at + CHAT_IMAGE_UPLOAD_EXPIRY > now);
    }

    fn taken(&self, id: &ImageId) -> bool {
        self.used.contains(id)
            || self.arriving.iter().any(|(_, other)| other == id)
            || self.waiting.keys().any(|(_, other)| other == id)
    }

    pub(crate) fn admit(
        &mut self,
        guest: u32,
        id: ImageId,
        len: u32,
        now: Instant,
    ) -> Result<(), BlobRefusal> {
        if !(1..=BLOB_MAX_LEN).contains(&len) {
            return Err(BlobRefusal::TooLarge);
        }
        self.expire(now);
        if self.taken(&id) {
            return Err(BlobRefusal::Duplicate);
        }
        let arriving = self.arriving.iter().filter(|key| key.0 == guest).count();
        if arriving >= CHAT_IMAGE_UPLOADS_WAITING {
            return Err(BlobRefusal::Full);
        }
        let waiting = self.waiting.iter().filter(|(key, _)| key.0 == guest);
        let waiting: Vec<(Instant, (u32, ImageId))> =
            waiting.map(|(key, held)| (held.at, *key)).collect();
        if arriving + waiting.len() >= CHAT_IMAGE_UPLOADS_WAITING
            && let Some((_, oldest)) = waiting.iter().min()
        {
            self.waiting.remove(oldest);
        }
        self.arriving.insert((guest, id));
        Ok(())
    }

    pub(crate) fn abandon(&mut self, guest: u32, id: ImageId) {
        self.arriving.remove(&(guest, id));
    }

    pub(crate) fn hold(&mut self, guest: u32, id: ImageId, sealed: Arc<Vec<u8>>, now: Instant) {
        self.expire(now);
        if self.arriving.remove(&(guest, id)) {
            self.waiting.insert((guest, id), Held { sealed, at: now });
        }
    }

    pub(crate) fn claim(&mut self, guest: u32, id: ImageId, now: Instant) -> Option<Arc<Vec<u8>>> {
        self.expire(now);
        let held = self.waiting.remove(&(guest, id))?;
        self.used.insert(id);
        Some(held.sealed)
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
        self.used.insert(id);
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

    pub(crate) fn locked(&self, id: &ImageId) -> Option<Stored> {
        self.stored.get(id).cloned()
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
