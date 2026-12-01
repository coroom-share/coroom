use super::*;

pub(crate) fn guest_video(app: &mut App) {
    video(app);
}

pub(crate) fn guest_video_forwarding(app: &mut App) {
    video(app);
    app.update(Message::Guest(Msg::ForwardingChanged(true)));
    still(app);
}

pub(crate) fn guest_video_forwarding_later(app: &mut App) {
    guest_video_forwarding(app);
    later(app, NOTICE);
}

pub(crate) fn guest_video_released(app: &mut App) {
    guest_video_forwarding(app);
    later(app, NOTICE);
    app.update(Message::Guest(Msg::ForwardingChanged(false)));
}

pub(crate) fn guest_immersive_notice(app: &mut App) {
    video(app);
    app.update(Message::Guest(Msg::ForwardingChanged(true)));
    app.update(Message::Guest(Msg::ToggleImmersive));
    app.update(Message::FullscreenChanged(true));
}

pub(crate) fn guest_immersive(app: &mut App) {
    guest_immersive_notice(app);
    later(app, NOTICE);
}

pub(crate) fn guest_sound_menu(app: &mut App) {
    video(app);
    app.update(Message::Guest(Msg::GameVolume(70)));
    app.update(Message::Guest(Msg::ToggleSoundMenu));
}

pub(crate) fn guest_away_home(app: &mut App) {
    video(app);
    app.update(Message::Event(Event::Activity {
        user: 2,
        activity: coroom_transport::proto::signal::Activity::Hosting,
    }));
    app.update(Message::Navigate(Page::Home));
    app.page_change = None;
}

pub(crate) fn guest_away_pads(app: &mut App) {
    guest_people(app);
    app.update(Message::Navigate(Page::Settings));
    app.settings_page.page = crate::ui::screens::settings::SettingsPage::Gamepads;
    crate::ui::controllers::shots::sending(app);
    app.page_change = None;
    app.toasts.clear();
}

pub(crate) fn guest_video_still(app: &mut App) {
    video(app);
    still(app);
}

pub(crate) fn guest_fullscreen_still(app: &mut App) {
    video(app);
    app.update(Message::FullscreenChanged(true));
    still(app);
}

pub(crate) fn guest_connection(app: &mut App) {
    video(app);
    app.update(Message::Guest(Msg::ToggleStats));
    settled(app);
}

pub(crate) fn guest_video_off(app: &mut App) {
    guest_talking(app);
    app.update(Message::Guest(Msg::ToggleVideo));
    still(app);
    settled(app);
}

pub(crate) fn guest_reconnecting(app: &mut App) {
    video(app);
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnecting {
        attempt: 2,
        of: 5,
        retry_in: Duration::from_secs(3),
        reason: "la red dejó de responder".to_owned(),
    })));
    app.toasts.clear();
}

pub(crate) fn stalled(app: &mut App) {
    app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
        true,
    ))));
    app.now += super::super::STALL_CUE;
    app.update(Message::Tick);
}

pub(crate) fn guest_unreachable(app: &mut App) {
    guest_reconnecting(app);
    app.update(Message::Event(Event::GuestEnded(Some(
        crate::ui::app::GuestEnd::from(coroom_session::SessionError::Network(String::new())),
    ))));
    app.toasts.clear();
}

pub(crate) fn guest_audio_lost(app: &mut App) {
    video(app);
    still(app);
    app.update(Message::Event(Event::Guest(SessionEvent::Audio(
        coroom_session::remote::audio::AudioIssue::SpeakerLost(
            coroom_session::audio::AudioError::DeviceLost,
        ),
    ))));
}

pub(crate) fn guest_audio_choose(app: &mut App) {
    guest_audio_lost(app);
    app.update(Message::Guest(Msg::ToggleDevices));
    let device = |name: &str, description: &str| crate::ui::app::AudioDevice {
        name: name.to_owned(),
        description: description.to_owned(),
        input: false,
        default: false,
    };
    app.settings_page.audio_devices = crate::ui::app::Load::Loaded(vec![
        device(
            "usb-headphones",
            crate::ui::shots::sample("Sample headphones", "Auriculares de ejemplo"),
        ),
        device(
            "speakers",
            crate::ui::shots::sample("Sample speakers", "Altavoces de ejemplo"),
        ),
    ]);
}

pub(crate) fn guest_controller_lost(app: &mut App) {
    video(app);
    still(app);
    let name = crate::ui::shots::sample("Sample controller", "Mando de ejemplo");
    let pad = sample_pad(0x1234, 0x5678, name, PadKind::Hid, true);
    app.update(Message::Guest(Msg::Pads(vec![pad], PadLink::default())));
    app.toasts.clear();
    app.update(Message::Guest(Msg::Pads(Vec::new(), PadLink::default())));
}

pub(crate) fn guest_relay_cgnat(app: &mut App) {
    video(app);
    app.update(Message::Event(Event::Guest(SessionEvent::Candidates {
        guest: None,
        candidates: Vec::new(),
        relay_reason: Some(
            "no address answered: the NAT of one of the two does not open (CGNAT)".to_owned(),
        ),
    })));
    app.update(Message::Event(Event::Guest(SessionEvent::Reconnected {
        path: Path::Relayed,
    })));
    let mut stats = sample_stats();
    stats.summary.total.p50_us = 82_000;
    if let Some(link) = stats.summary.link.as_mut() {
        link.path = "relay".to_owned();
        link.rtt_ms = 61.0;
    }
    app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    still(app);
    app.toasts.clear();
}
