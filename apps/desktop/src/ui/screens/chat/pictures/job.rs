use std::sync::{Mutex, PoisonError};

use super::*;
use crate::clip;

#[derive(Debug, Clone)]
pub struct Source {
    pub ticket: u64,
    pub offered: Arc<Offered>,
}

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.ticket == other.ticket
    }
}

#[derive(Debug, Clone)]
pub struct Parcel {
    pub ticket: u64,
    pub picture: Arc<Picture>,
    pub text: String,
}

impl PartialEq for Parcel {
    fn eq(&self, other: &Self) -> bool {
        self.ticket == other.ticket && self.text == other.text
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PictureJob {
    Paste(u64),
    Pick(u64),
    Prepare(Vec<Source>),
    Send(Vec<Parcel>),
    Cancel(ChatImageId),
    Fetch(ChatImageId),
    Blur(ChatImageId, ChatPreview),
    Decode(ChatImageId, Spot, u32),
    Play(ChatImageId, Spot, u32),
    Upload(Large),
    Save(ChatImageId, String),
}

static PREPARING: Mutex<()> = Mutex::new(());

fn load(offered: Offered) -> Result<Arc<Ready>, LoadError> {
    let read = clip::read(offered)?;
    let _turn = PREPARING.lock().unwrap_or_else(PoisonError::into_inner);
    let picture = clip::load(read)?;
    let side = thumb_side(picture.width, picture.height);
    let still = thumb(&picture.bytes, side).map_err(LoadError::Picture)?;
    Ok(Arc::new(Ready {
        picture: Arc::new(picture),
        still,
    }))
}

pub fn prepare(Source { ticket, offered }: Source, notify: &dyn Fn(PictureMsg)) {
    let ready = load(Arc::unwrap_or_clone(offered));
    if let Err(err) = &ready {
        tracing::warn!(error = %err, "attached image not prepared");
    }
    notify(PictureMsg::Prepared(ticket, ready));
}

pub fn play(
    id: ChatImageId,
    spot: Spot,
    side: u32,
    bytes: Arc<Vec<u8>>,
    notify: &dyn Fn(PictureMsg),
) {
    let mut film = match Film::open(bytes, side) {
        Ok(film) => film,
        Err(err) => {
            tracing::warn!(error = ?err, "animation not played");
            return notify(PictureMsg::Reel(id, spot, None));
        }
    };
    let (sender, shots): (Sender<Shot>, _) = bounded(FRAMES_AHEAD);
    let awaited = Arc::new(AtomicBool::new(false));
    let frames = Frames {
        shots,
        awaited: Arc::clone(&awaited),
    };
    notify(PictureMsg::Reel(id, spot, Some(frames)));
    loop {
        match film.next_frame() {
            Ok((still, delay)) => {
                if sender.send(Shot { still, delay }).is_err() {
                    return;
                }
                if awaited.swap(false, Ordering::SeqCst) {
                    notify(PictureMsg::Rolled);
                }
            }
            Err(err) => {
                tracing::warn!(error = ?err, "animation stopped");
                return notify(PictureMsg::Reel(id, spot, None));
            }
        }
    }
}
