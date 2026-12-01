use super::*;
use crate::ui::app::GuestEnd;
use crate::ui::app::tests::app;
use coroom_render::{PresentFrame, PresentImage};
use coroom_session::SessionError;

fn frame() -> PresentFrame {
    PresentFrame {
        frame_id: 1,
        width: 2,
        height: 2,
        image: PresentImage::I420 {
            y: vec![16; 4],
            u: vec![128],
            v: vec![128],
            y_stride: 2,
            uv_stride: 1,
        },
        color: coroom_render::ColorInfo::SDR,
    }
}

fn watching() -> App {
    let mut app = app();
    start(&mut app, "K7Q2MZ".into());
    let feed = VideoFeed::detached();
    feed.push(frame(), None, None);
    app.update(Message::Event(Event::GuestStarted(Ok(feed))));
    app.update(Message::Event(Event::Guest(SessionEvent::Connected {
        path: Path::Direct,
        remote: "192.0.2.10:4433".parse().expect("dirección"),
    })));
    app.update(Message::Guest(Msg::Continue));
    app.update(Message::Event(Event::GuestStats(Box::new(
        shots::sample_stats(),
    ))));
    app
}

fn set_added(app: &mut App, added_ms: u64, loss: f64, rtt: f64) {
    let mut stats = shots::sample_stats();
    stats.summary.total.p50_us = added_ms * 1000;
    if let Some(link) = stats.summary.link.as_mut() {
        link.loss_percent = loss;
        link.rtt_ms = rtt;
    }
    app.update(Message::Event(Event::GuestStats(Box::new(stats))));
}

fn pill_label(app: &App) -> (String, Option<Tone>) {
    let state = app.guest.as_ref().expect("invitado");
    let pill = pill(state);
    (pill.label(), pill.tone)
}

mod beside;
mod connecting;
mod devices;
mod hints;
mod input;
mod lifecycle;
mod notices;
mod offer;
mod offer_room;
mod pad;
mod panel;
mod picker;
mod pill;
mod stalled;
mod talking;
mod trouble;
mod voices;
mod voices_own;
