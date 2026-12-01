use super::*;

pub(crate) fn joined(app: &mut App, estimate: bool, frame: bool) {
    signed_in(app, Page::Home);
    app.update(Message::Home(crate::ui::screens::home::Msg::Code(
        "K7Q2MZ".to_owned(),
    )));
    app.update(Message::Home(crate::ui::screens::home::Msg::Join));
    let feed = VideoFeed::detached();
    if frame {
        feed.push(
            game_frame(2, 1280, 720),
            Some(cursor()),
            Some(cursor_image()),
        );
    }
    app.update(Message::Event(Event::GuestStarted(Ok(feed))));
    app.update(Message::Event(Event::Guest(SessionEvent::Joined {
        host_name: "Bea".to_owned(),
        host_fingerprint: "b7".repeat(32),
        safety_number: safety(),
    })));
    app.update(Message::Event(Event::Guest(SessionEvent::EpochChanged {
        epoch: 1,
    })));
    app.update(Message::Event(Event::Guest(SessionEvent::Connected {
        path: Path::Direct,
        remote: "192.0.2.10:4433".parse().expect("dirección"),
    })));
    if estimate {
        app.update(Message::Event(Event::Guest(
            SessionEvent::QualityEstimate {
                rtt_ms: 18.4,
                level: QualityLevel::from_rtt_ms(18.4),
            },
        )));
    }
    app.toasts.clear();
}

pub(crate) fn guest_connecting(app: &mut App) {
    joined(app, false, false);
    if let Some(state) = app.guest.as_mut() {
        state.path = None;
    }
    chat_members(app);
    chat::shots::conversation(app);
    app.update(Message::Guest(Msg::TogglePanel(Tab::Chat)));
    app.chat.composing = false;
}

pub(crate) fn guest_estimate(app: &mut App) {
    joined(app, true, false);
}

pub(crate) fn video(app: &mut App) {
    joined(app, true, true);
    app.update(Message::Guest(Msg::Continue));
    app.update(Message::Event(Event::Guest(SessionEvent::VideoCodec {
        codec: coroom_session::codec::Codec::Av1,
        detail: "decoded by Vulkan Video".to_owned(),
    })));
    app.update(Message::Event(Event::GuestStats(Box::new(sample_stats()))));
    app.update(Message::PointerMoved);
    app.toasts.clear();
    if let Some(state) = app.guest.as_mut() {
        state.phase = Phase::Video;
        state.bar_until = app.now + Duration::from_secs(3);
        state.bar_shown_at = app.now - Duration::from_secs(1);
        state.video_at = Some(app.now - Duration::from_secs(1));
    }
}

pub(super) fn settled(app: &mut App) {
    let second = Duration::from_secs(1);
    if let Some(state) = app.guest.as_mut() {
        state.panel_at -= second;
        state.bar_shown_at -= second;
        state.closing = None;
        if let Some(at) = state.video_at.as_mut() {
            *at -= second;
        }
        for at in state.talk_since.values_mut() {
            *at -= second;
        }
    }
}

pub(super) fn later(app: &mut App, elapsed: Duration) {
    if let Some(state) = app.guest.as_mut() {
        let back = |at: &mut std::time::Instant| *at -= elapsed;
        back(&mut state.bar_until);
        back(&mut state.bar_shown_at);
        back(&mut state.panel_at);
        if let Some((_, at)) = state.notice.as_mut() {
            back(at);
        }
        for at in state.talk_since.values_mut() {
            back(at);
        }
    }
}

pub(super) fn still(app: &mut App) {
    if let Some(state) = app.guest.as_mut() {
        state.bar_until = app.now - Duration::from_secs(1);
    }
}
