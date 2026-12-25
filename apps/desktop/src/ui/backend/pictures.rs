use super::*;
use crate::clip;
use crate::ui::screens::chat::{
    self, ChatImageId, ChatImageState, Offered, Parcel, PictureJob, PictureMsg, Spot,
};

const PASTE_WAIT: Duration = Duration::from_secs(2);

fn tell(notify: &Notify) -> impl Fn(PictureMsg) + '_ {
    |msg| notify(Message::Chat(chat::Msg::Picture(msg)))
}

fn wait<T>(work: impl Future<Output = T>) -> Option<T> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| tracing::warn!(error = %err, "no runtime for the clipboard"))
        .ok()
        .map(|runtime| runtime.block_on(work))
}

pub(super) fn pasted(ticket: u64, found: Option<Vec<Offered>>) -> PictureMsg {
    let late = found.is_none();
    match found.filter(|offered| !offered.is_empty()) {
        Some(offered) => PictureMsg::Pasted(ticket, offered),
        None => PictureMsg::NothingToPaste { ticket, late },
    }
}

pub(super) fn done(saved: Option<Result<Option<PathBuf>, String>>) -> bool {
    if let Some(Err(err)) = &saved {
        tracing::warn!(error = %err, "image not saved");
    }
    matches!(saved, Some(Ok(_)))
}

impl Backend {
    pub(crate) fn picture(&self, job: PictureJob) {
        match job {
            PictureJob::Paste(ticket) => self.spawn("paste", move |notify| {
                let found = wait(async { tokio::time::timeout(PASTE_WAIT, clip::paste()).await });
                tell(&notify)(pasted(ticket, found.and_then(Result::ok)));
            }),
            PictureJob::Pick(ticket) => self.spawn("pick", move |notify| {
                let offered = wait(clip::pick()).unwrap_or_default();
                tell(&notify)(PictureMsg::Picked(ticket, offered));
            }),
            PictureJob::Prepare(sources) => {
                for source in sources {
                    self.spawn("picture", move |notify| {
                        chat::prepare(source, &tell(&notify));
                    });
                }
            }
            PictureJob::Send(parcels) => self.send_pictures(parcels),
            PictureJob::Cancel(id) => self.in_room(move |session, tell| {
                tell(PictureMsg::Cancelled(id, session.cancel_chat_image(id)));
            }),
            PictureJob::Fetch(id) => self.in_room(move |session, tell| {
                if !session.fetch_chat_image(id) {
                    let state = session.chat_image_state(id);
                    let state = state.unwrap_or(ChatImageState::Gone);
                    tell(PictureMsg::Known(id, state));
                }
            }),
            PictureJob::Blur(id, preview) => self.spawn("picture", move |notify| {
                tell(&notify)(PictureMsg::Blurred(id, chat::blurred(&preview)));
            }),
            PictureJob::Decode(id, spot, side) => {
                self.with_picture(id, move |bytes, tell| {
                    let still = match spot {
                        Spot::Chat => chat::thumb(&bytes, side),
                        Spot::Viewer => chat::decode(&bytes, side),
                    };
                    let still =
                        still.map_err(|err| tracing::warn!(error = ?err, "image not decoded"));
                    tell(PictureMsg::Decoded(id, spot, side, still.ok()));
                });
            }
            PictureJob::Play(id, spot, side) => {
                self.with_picture(id, move |bytes, tell| {
                    chat::play(id, spot, side, bytes, tell);
                });
            }
            PictureJob::Save(id, name) => self.with_picture(id, move |bytes, tell| {
                tell(PictureMsg::Saved(done(wait(clip::save(name, bytes)))));
            }),
            PictureJob::Upload(_) => {}
        }
    }

    fn in_room(&self, job: impl FnOnce(&RemoteSession, &dyn Fn(PictureMsg)) + Send + 'static) {
        if let Some(session) = self.chat_session() {
            self.spawn("chat", move |notify| job(&lock(&session), &tell(&notify)));
        }
    }

    fn with_picture(
        &self,
        id: ChatImageId,
        job: impl FnOnce(Arc<Vec<u8>>, &dyn Fn(PictureMsg)) + Send + 'static,
    ) {
        let session = self.chat_session();
        self.spawn("picture", move |notify| {
            let found = session.map(|session| {
                let session = lock(&session);
                let state = || session.chat_image_state(id);
                session.chat_image(id).ok_or_else(state)
            });
            match found {
                Some(Ok(bytes)) => job(bytes, &tell(&notify)),
                missing => {
                    let state = missing.and_then(Result::err).flatten();
                    let state = state.unwrap_or(ChatImageState::Gone);
                    tell(&notify)(PictureMsg::Missing(id, state));
                }
            }
        });
    }

    fn send_pictures(&self, parcels: Vec<Parcel>) {
        let session = self.chat_session();
        self.spawn("chat", move |notify| {
            for parcel in parcels {
                let posted = match &session {
                    Some(session) => lock(session)
                        .send_chat_image(&parcel.picture, &parcel.text)
                        .map_err(|err| {
                            tracing::warn!(error = %err, "chat image not sent");
                            crate::remote::session_text(&err)
                        }),
                    None => Err(t!("chat-not-there-is-room").to_owned()),
                };
                tell(&notify)(PictureMsg::Posted(parcel.ticket, posted));
            }
        });
    }

    pub(crate) fn notify(&self) -> Notify {
        Arc::clone(&self.notify)
    }
}
