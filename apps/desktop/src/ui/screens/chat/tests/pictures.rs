use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};

use coroom_session::codec::picture::{Format, Preview};
use coroom_session::remote::ChatImageFailure;

use super::*;

mod arriving;
mod cancelling;
mod clicking;
mod keeping;
mod layers;
mod measure;
mod order;
mod outgoing;
mod pasting;
mod player;
mod reels;
mod sight;
mod tray;
mod uploads;
mod viewer;
mod waiting;

fn id(value: u8) -> ChatImageId {
    ChatImageId([value; 16])
}

fn still(width: u32, height: u32) -> Still {
    Still::from_rgba(width, height, vec![0; (width * height * 4) as usize])
}

fn ready() -> Arc<Ready> {
    Arc::new(Ready {
        picture: Arc::new(Picture {
            format: Format::Png,
            width: 600,
            height: 400,
            bytes: vec![1, 2, 3],
            preview: Preview {
                width: 1,
                height: 1,
                rgb: vec![0; 3],
            },
        }),
        still: still(4, 4),
    })
}

fn picture(value: u8, format: ChatImageFormat) -> ChatPicture {
    ChatPicture {
        id: id(value),
        format,
        width: 1200,
        height: 800,
        bytes: 1000,
        preview: ChatPreview {
            width: 1,
            height: 1,
            rgb: vec![0; 3],
        },
    }
}

fn sending(app: &mut App) -> u64 {
    let ticket = attached(app, 1)[0];
    app.update(Message::Chat(Msg::Send));
    ticket
}

fn with_picture(value: u8, own: bool) -> ChatLine {
    ChatLine {
        image: Some(picture(value, ChatImageFormat::Png)),
        ..line(if own { 1 } else { 2 }, "Carla", "", own)
    }
}

fn conversation(count: u8) -> App {
    let mut app = chat_open();
    for n in 1..=count {
        message(&mut app, with_picture(n, false));
        state(&mut app, n, ChatImageState::Ready);
    }
    app
}

fn viewed(app: &App) -> Option<ChatImageId> {
    app.chat.pictures.viewer.as_ref().map(|viewer| viewer.id)
}

fn animated(value: u8) -> ChatLine {
    ChatLine {
        image: Some(picture(value, ChatImageFormat::Gif)),
        ..with_picture(value, false)
    }
}

fn tell(app: &mut App, msg: PictureMsg) -> Vec<PictureJob> {
    jobs(app.update(Message::Chat(Msg::Picture(msg))))
}

fn jobs(effects: Vec<Effect>) -> Vec<PictureJob> {
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Picture(job) => Some(job),
            _ => None,
        })
        .collect()
}

fn state(app: &mut App, value: u8, state: ChatImageState) -> Vec<PictureJob> {
    let id = id(value);
    let event = SessionEvent::ChatImage { id, state };
    jobs(app.update(Message::Event(Event::Guest(event))))
}

fn chat_open() -> App {
    let mut app = guest_app();
    app.update(Message::Chat(Msg::Open));
    app
}

fn encoded(count: usize) -> Vec<Offered> {
    vec![Offered::Encoded(vec![0]); count]
}

fn picking(app: &mut App) -> u64 {
    match tell(app, PictureMsg::Attach).as_slice() {
        [PictureJob::Pick(ticket)] => *ticket,
        other => panic!("{other:?}"),
    }
}

fn pick(app: &mut App, offered: Vec<Offered>) -> Vec<PictureJob> {
    let ticket = picking(app);
    tell(app, PictureMsg::Picked(ticket, offered))
}

fn pasting(app: &mut App) -> u64 {
    match tell(app, PictureMsg::Paste).as_slice() {
        [PictureJob::Paste(ticket)] => *ticket,
        other => panic!("{other:?}"),
    }
}

fn attached(app: &mut App, count: usize) -> Vec<u64> {
    let prepared: Vec<u64> = pick(app, encoded(count))
        .into_iter()
        .flat_map(|job| match job {
            PictureJob::Prepare(sources) => sources,
            other => panic!("{other:?}"),
        })
        .map(|source| source.ticket)
        .collect();
    for ticket in &prepared {
        assert!(tell(app, PictureMsg::Prepared(*ticket, Ok(ready()))).is_empty());
    }
    prepared
}

fn parcels(jobs: &[PictureJob]) -> Vec<(u64, String)> {
    jobs.iter()
        .flat_map(|job| match job {
            PictureJob::Send(parcels) => parcels.clone(),
            other => panic!("{other:?}"),
        })
        .map(|parcel| (parcel.ticket, parcel.text))
        .collect()
}
