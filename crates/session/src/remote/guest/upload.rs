use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use coroom_transport::PeerConnection;
use coroom_transport::bulk::BulkPacer;
use coroom_transport::proto::blob::{BlobReply, BlobRequest};
use coroom_transport::proto::control::ChatImage;
use coroom_transport::quic::{ControlSender, read_blob_frame, write_blob_frame, write_paced};
use tracing::debug;

use super::super::chat::image::{
    CHAT_IMAGE_PROGRESS_PERIOD, CHAT_IMAGE_STALL, CHAT_IMAGE_UPLOAD_EXPIRY, ChatImageId, ImageId,
    Turn,
};
use super::super::chat::{CHAT_ECHO_EXPIRY, ChatError, send_own};
use super::super::{Core, SessionEvent, lock};

pub(crate) struct Upload {
    pub(crate) connection: PeerConnection,
    pub(crate) control: ControlSender,
    pub(crate) pacer: Arc<Mutex<BulkPacer>>,
    pub(crate) own_leaf: u32,
    pub(crate) text: String,
    pub(crate) image: ChatImage,
    pub(crate) sealed: Vec<u8>,
}

pub(crate) async fn upload_image(core: Arc<Core>, upload: Upload, turn: Turn) {
    let id = upload.image.id;
    turn.come().await;
    if let Err(reason) = send(&core, upload).await {
        debug!(image = %ChatImageId(id), %reason, "chat image not sent");
        let failed = lock(&core.images.shelf).drop_outgoing(id, true);
        core.image_states(failed.map(|state| (id, state)));
    }
    lock(&core.images.uploads).remove(&id);
}

fn progress(core: &Core, id: ImageId, sent: usize) {
    let state = lock(&core.images.shelf).sent(id, sent as u32);
    if let Some(state) = state {
        core.emit(SessionEvent::ChatImage {
            id: ChatImageId(id),
            state,
        });
    }
}

async fn send(core: &Core, upload: Upload) -> Result<(), String> {
    let id = upload.image.id;
    let len = upload.sealed.len();
    let (mut send, mut recv) = upload
        .connection
        .open_blob()
        .await
        .map_err(|err| err.to_string())?;
    let request = BlobRequest::Put {
        id,
        len: len as u32,
    };
    write_blob_frame(&mut send, &request)
        .await
        .map_err(|err| err.to_string())?;
    let mut told = Instant::now();
    let wrote = write_paced(
        &upload.connection,
        &mut send,
        &upload.sealed,
        &upload.pacer,
        |sent| {
            if sent == len || told.elapsed() >= CHAT_IMAGE_PROGRESS_PERIOD {
                told = Instant::now();
                progress(core, id, sent);
            }
        },
    )
    .await;
    let _ = send.finish();
    let reply = tokio::time::timeout(CHAT_IMAGE_STALL, read_blob_frame(&mut recv))
        .await
        .map_err(|_| "the host did not confirm the upload".to_owned())?;
    match reply {
        Ok(BlobReply::Stored) => {}
        Ok(BlobReply::Refused(refusal)) => return Err(refusal.to_string()),
        Ok(BlobReply::Found { .. }) => return Err("an answer that makes no sense".to_owned()),
        Err(err) => return Err(wrote.err().unwrap_or(err).to_string()),
    }
    tokio::time::timeout(CHAT_IMAGE_UPLOAD_EXPIRY / 2, announce(core, &upload))
        .await
        .map_err(|_| "its message had to wait too long for its turn".to_owned())?
        .map_err(|err| err.to_string())?;
    let echoed = async {
        loop {
            let echoed = core.images.echoed.notified();
            if !lock(&core.images.shelf).is_outgoing(&id) {
                return;
            }
            echoed.await;
        }
    };
    tokio::time::timeout(CHAT_ECHO_EXPIRY, echoed)
        .await
        .map_err(|_| "the host did not answer with the message".to_owned())
}

async fn announce(core: &Core, upload: &Upload) -> Result<(), ChatError> {
    loop {
        let image = Some(upload.image.clone());
        match send_own(core, &upload.control, upload.own_leaf, &upload.text, image) {
            Err(ChatError::TooFast { wait_secs }) => {
                tokio::time::sleep(Duration::from_secs(wait_secs)).await;
            }
            sent => return sent,
        }
    }
}
