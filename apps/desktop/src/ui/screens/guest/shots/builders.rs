use super::*;

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("11-connecting", guest_connecting),
    ("12-estimate", guest_estimate),
    ("13-video", guest_video),
    ("13-video-still", guest_video_still),
    ("13-video-stalled", |app| {
        video(app);
        app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
            true,
        ))));
    }),
    ("13-video-narrow", |app| {
        guest_people(app);
        app.update(Message::Guest(Msg::ToggleSoundMenu));
        app.window = iced_core::Size::new(
            crate::ui::shots::NARROW.0 as f32,
            crate::ui::shots::NARROW.1 as f32,
        );
        settled(app);
    }),
    ("13-video-wide", |app| {
        video(app);
        app.window = iced_core::Size::new(
            crate::ui::shots::WIDE.0 as f32,
            crate::ui::shots::WIDE.1 as f32,
        );
    }),
    ("13-video-forwarding", guest_video_forwarding),
    ("13-video-forwarding-after", guest_video_forwarding_later),
    ("13-video-released", guest_video_released),
    ("13-video-sound", guest_sound_menu),
    ("13-immersive-notice", guest_immersive_notice),
    ("13-immersive", guest_immersive),
    ("13-immersive-stalled", |app| {
        guest_immersive(app);
        app.update(Message::Event(Event::Guest(SessionEvent::VideoStalled(
            true,
        ))));
        app.now += super::super::STALL_CUE;
    }),
    ("13-video-fullscreen-still", guest_fullscreen_still),
    ("14-connection", guest_connection),
    ("14-chat", guest_chat),
    ("14-bubbles", guest_bubbles),
    ("13-video-talking", guest_talking),
    ("13-video-off", guest_video_off),
    ("13-video-off-fullscreen", |app| {
        guest_video_off(app);
        app.update(Message::FullscreenChanged(true));
        still(app);
    }),
    ("13-video-off-narrow", |app| {
        guest_video_off(app);
        app.update(Message::Guest(Msg::ShowTab(Tab::Connection)));
        app.window = iced_core::Size::new(
            crate::ui::shots::NARROW.0 as f32,
            crate::ui::shots::NARROW.1 as f32,
        );
        app.toasts.clear();
        settled(app);
    }),
    ("13-nobody-shares", |app| {
        joined(app, true, false);
        app.update(Message::Event(Event::Guest(SessionEvent::Sharing(false))));
        app.update(Message::Tick);
        app.update(Message::Event(Event::Guest(SessionEvent::Members(vec![
            member(0, 0, "Bea", false),
            member(1, 1, "Ana", true),
            member(2, 2, "Carla", false),
        ]))));
        app.update(Message::Event(Event::GuestStats(Box::new(sample_stats()))));
        app.toasts.clear();
        settled(app);
    }),
    ("14-people", guest_people),
    ("14-people-pad-not-created", guest_pad_failed),
    ("14-people-no-pad", guest_no_pad),
    ("13-video-choose-pad", guest_pad_picker),
    ("16-out-of-room", guest_away_home),
    ("16-out-of-room-pads", guest_away_pads),
    ("15-reconnecting", guest_reconnecting),
    ("15-relay-cgnat", guest_relay_cgnat),
];
