use std::sync::Arc;
use std::time::Instant;

use coroom_transport::PeerConnection;
use coroom_transport::proto::blob::{BlobRefusal, BlobReply, BlobRequest};
use coroom_transport::proto::control::CHAT_TAG_LEN;
use coroom_transport::quic::{read_blob, read_blob_frame, write_blob_frame};
use tracing::debug;

use super::super::chat::image::{
    CHAT_IMAGE_PROGRESS_PERIOD, CHAT_IMAGE_STALL, ChatImageFailure, ChatImageId, ChatImageState,
    ImageId, open_announced,
};
use super::super::{Core, SessionEvent, lock};

enum Missed {
    Gone,
    Invalid,
    Broken(String),
}

fn broken(err: impl ToString) -> Missed {
    Missed::Broken(err.to_string())
}

struct Fetching<'a> {
    core: &'a Core,
    id: ImageId,
}

impl Drop for Fetching<'_> {
    fn drop(&mut self) {
        if lock(&self.core.images.shelf).interrupted(self.id) {
            self.core.images.wake.notify_one();
        }
    }
}

async fn unwanted(core: &Core, id: ImageId) {
    loop {
        let changed = core.images.stale.notified();
        if !lock(&core.images.shelf).wants(&id) {
            return;
        }
        changed.await;
    }
}

pub(super) async fn fetch_images(core: Arc<Core>, connection: PeerConnection) {
    loop {
        let next = lock(&core.images.shelf).next();
        let Some(id) = next else {
            let closed = tokio::select! {
                () = core.images.wake.notified() => false,
                _ = connection.closed() => true,
            };
            if closed {
                return;
            }
            continue;
        };
        let _fetching = Fetching { core: &core, id };
        let fetched = tokio::select! {
            fetched = fetch(&core, &connection, id) => fetched,
            () = unwanted(&core, id) => continue,
        };
        let changes = match fetched {
            Ok(plain) => lock(&core.images.shelf).fetched(id, plain),
            Err(Missed::Broken(reason)) if connection.is_closed() => {
                debug!(image = %ChatImageId(id), %reason, "chat image left for the next connection");
                return;
            }
            Err(missed) => {
                let state = match missed {
                    Missed::Gone => ChatImageState::Gone,
                    Missed::Invalid => ChatImageState::Failed(ChatImageFailure::Invalid),
                    Missed::Broken(reason) => {
                        debug!(image = %ChatImageId(id), %reason, "chat image not received");
                        ChatImageState::Failed(ChatImageFailure::Fetch)
                    }
                };
                lock(&core.images.shelf).failed(id, state)
            }
        };
        core.image_states(changes);
    }
}

fn progress(core: &Core, id: ImageId, received: u32, total: u32) {
    let state = lock(&core.images.shelf).fetching(id, received.min(total), total);
    core.emit(SessionEvent::ChatImage {
        id: ChatImageId(id),
        state,
    });
}

async fn fetch(core: &Core, connection: &PeerConnection, id: ImageId) -> Result<Vec<u8>, Missed> {
    let image = lock(&core.chat).image(&id).ok_or(Missed::Gone)?;
    let total = image.sealed_len.saturating_sub(CHAT_TAG_LEN as u32);
    progress(core, id, 0, total);
    let (mut send, mut recv) = connection.open_blob().await.map_err(broken)?;
    write_blob_frame(&mut send, &BlobRequest::Get { id }, CHAT_IMAGE_STALL)
        .await
        .map_err(broken)?;
    let _ = send.finish();
    let reply = tokio::time::timeout(CHAT_IMAGE_STALL, read_blob_frame(&mut recv))
        .await
        .map_err(|_| broken("the host did not answer"))?
        .map_err(broken)?;
    match reply {
        BlobReply::Found { len } if len == image.sealed_len => {}
        BlobReply::Found { .. } => return Err(Missed::Invalid),
        BlobReply::Refused(BlobRefusal::Unknown) => return Err(Missed::Gone),
        BlobReply::Refused(refusal) => return Err(broken(refusal)),
        BlobReply::Stored => return Err(broken("an answer that makes no sense")),
    }
    let mut told = Instant::now();
    let sealed = read_blob(
        &mut recv,
        image.sealed_len as usize,
        CHAT_IMAGE_STALL,
        |received| {
            if told.elapsed() >= CHAT_IMAGE_PROGRESS_PERIOD {
                told = Instant::now();
                progress(core, id, received as u32, total);
            }
        },
    )
    .await
    .map_err(broken)?;
    let opened = tokio::task::spawn_blocking(move || open_announced(&image, &sealed)).await;
    opened.map_err(broken)?.map_err(|_| Missed::Invalid)
}
