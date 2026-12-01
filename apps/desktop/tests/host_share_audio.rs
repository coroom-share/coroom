#[path = "common/host.rs"]
mod support;

use support::*;

#[test]
fn a_window_without_per_app_audio_sends_the_system_mix() {
    let mut app = app();
    app.update(Message::Host(Msg::Mode(ShareMode::Window)));
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::App,
        targets: Vec::new(),
        targets_error: None,
        apps: Ok(playing(&["discord", "firefox", "juego"])),
    })));
    let excluded = [RememberedApp {
        key: "Discord".into(),
        name: "Discord".into(),
    }];
    assert_eq!(
        app.host.game_capture(&excluded),
        GameCapture::Apps(AppFilter::AllExcept(vec!["discord".into()]))
    );
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::App,
        targets: Vec::new(),
        targets_error: None,
        apps: Err("no".into()),
    })));
    assert_eq!(app.host.game_capture(&excluded), GameCapture::System);
}

#[test]
fn the_voice_switches_are_the_settings() {
    let mut app = app();
    app.screen = coroom_desktop::ui::app::Screen::Main;
    app.update(Message::Navigate(Page::Host));
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: Vec::new(),
        targets_error: None,
        apps: Ok(Vec::new()),
    })));
    assert!(
        !app.settings.room.guests_muted,
        "por defecto entran hablando"
    );
    assert!(app.update(Message::Host(Msg::GuestsMuted(true))).is_empty());
    app.update(Message::Host(Msg::Voice(false)));
    assert!(app.settings.room.guests_muted && !app.settings.audio.host_voice);
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    match app.update(Message::Host(Msg::Start)).as_slice() {
        [Effect::StartHost(request)] => assert!(request.guests_muted && !request.voice),
        other => panic!("se esperaba abrir la sala: {other:?}"),
    }
    app.update(Message::Event(Event::HostStarted(
        Ok(VideoFeed::detached()),
    )));
    assert_eq!(
        app.host.room.as_ref().map(|room| room.guests_muted),
        Some(true),
        "el aviso de la sala dice cómo entran"
    );
}
