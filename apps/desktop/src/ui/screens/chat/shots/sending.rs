use coroom_session::codec::picture::Format;
use coroom_session::remote::ChatImageFailure;
use iced_widget::text_editor;

use super::steps::*;
use super::*;
use crate::ui::app::Effect;
use crate::ui::screens::chat::{ChatImageState, Msg, Offered, PictureJob, PictureMsg};
use crate::ui::shots::sample;

pub(super) fn attach(app: &mut App, samples: &[(&Sample, Format)]) {
    let offered = samples.iter().map(|_| Offered::Encoded(Vec::new()));
    let effects = pick(app, offered.collect());
    for effect in effects {
        let Effect::Picture(PictureJob::Prepare(sources)) = effect else {
            continue;
        };
        for (source, (sample, format)) in sources.iter().zip(samples) {
            let ready = Ok(sample.ready(*format));
            tell(app, PictureMsg::Prepared(source.ticket, ready));
        }
    }
    app.chat.composing = false;
}

pub(super) fn tray(app: &mut App) {
    let (map, meal) = (Sample::map(1), Sample::meal(2));
    attach(app, &[(&map, Format::Png), (&meal, Format::Gif)]);
    let text = sample(
        "this way, not over the bridge",
        "por aquí, no por el puente",
    );
    app.chat.draft = text_editor::Content::with_text(text);
}

pub(super) fn full(app: &mut App) {
    let (map, meal) = (Sample::map(1), Sample::meal(2));
    let kinds = [
        (&map, Format::Png),
        (&meal, Format::Gif),
        (&meal, Format::Jpeg),
    ];
    attach(app, &kinds);
    let more = vec![Offered::Encoded(Vec::new()); 2];
    pick(app, more);
    app.chat.composing = false;
}

pub(super) fn send(app: &mut App, sample: &Sample) {
    app.chat.set_utc_offset(0, app.now);
    attach(app, &[(sample, Format::Png)]);
    app.update(Message::Chat(Msg::Send));
    let ticket = app.chat.pictures.outgoing.last().map(|item| item.ticket);
    if let Some(ticket) = ticket {
        tell(app, PictureMsg::Posted(ticket, Ok(sample.id)));
    }
    for item in &mut app.chat.pictures.outgoing {
        "21:06".clone_into(&mut item.clock);
    }
}

pub(super) fn sending(app: &mut App) {
    let map = Sample::map(1);
    send(app, &map);
    let (sent, total) = (64, 100);
    let state = ChatImageState::Sending { sent, total };
    session(app, SessionEvent::ChatImage { id: map.id, state });
}

pub(super) fn failed(app: &mut App) {
    let map = Sample::map(1);
    send(app, &map);
    let state = ChatImageState::Failed(ChatImageFailure::Send);
    session(app, SessionEvent::ChatImage { id: map.id, state });
}
