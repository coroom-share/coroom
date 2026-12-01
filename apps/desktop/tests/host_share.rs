#[path = "common/host.rs"]
mod support;

use support::*;

#[test]
fn sharing_the_screen_sends_every_app_but_the_removed_ones() {
    let mut app = app();
    app.screen = coroom_desktop::ui::app::Screen::Main;
    assert_eq!(
        app.update(Message::Navigate(Page::Host)),
        [Effect::LoadShareOptions(SourceChoice::Screen)]
    );
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: Vec::new(),
        targets_error: None,
        apps: Ok(playing(&["juego.exe", "discord.exe"])),
    })));
    let rows = app.host.audio_rows(&app.settings.audio.excluded_apps);
    assert!(rows.iter().all(|row| row.checked), "todas marcadas");
    let effects = app.update(Message::Host(Msg::AppAudio(
        "Discord.exe".into(),
        "Discord".into(),
        false,
    )));
    assert!(effects.is_empty(), "se guarda al poco: {effects:?}");
    assert_eq!(
        app.flush_settings(),
        Some(Effect::SaveSettings),
        "se recuerda"
    );
    assert_eq!(app.settings.audio.excluded_apps[0].key, "discord.exe");
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: Vec::new(),
        targets_error: None,
        apps: Ok(playing(&["juego.exe"])),
    })));
    let rows = app.host.audio_rows(&app.settings.audio.excluded_apps);
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .any(|row| row.key == "discord.exe" && !row.checked)
    );
    app.update(Message::Host(Msg::Voice(true)));
    let effects = app.update(Message::Host(Msg::Start));
    assert_eq!(
        effects,
        [Effect::StartHost(HostRequest {
            source: SourceChoice::Screen,
            share: ShareChoice::default(),
            input_token: None,
            audio: GameCapture::Apps(AppFilter::AllExcept(vec!["discord.exe".into()])),
            voice: true,
            guests_muted: false,
        })],
        "la sala de espera sigue hasta que la sala abra"
    );
    assert!(app.host.starting && app.host.is_open());
    assert!(
        app.update(Message::Host(Msg::Start)).is_empty(),
        "una sola sala"
    );
    app.update(Message::Event(Event::HostStarted(Err(
        "no hay pantalla".into()
    ))));
    assert!(!app.host.is_open());
    assert_eq!(app.host.error.as_deref(), Some("no hay pantalla"));
}

#[test]
fn sharing_a_window_sends_every_app_but_the_removed_ones() {
    let mut app = app();
    app.update(Message::Navigate(Page::Host));
    assert_eq!(
        app.update(Message::Host(Msg::Mode(ShareMode::Window))),
        [Effect::LoadShareOptions(SourceChoice::App)]
    );
    let game = window(7, "Juego", Some("juego.exe"));
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::App,
        targets: vec![game.clone(), window(8, "Navegador", Some("firefox.exe"))],
        targets_error: None,
        apps: Ok(playing(&["juego.exe", "discord.exe", "firefox.exe"])),
    })));
    assert_eq!(app.host.target, Some(game.clone()));
    let rows = app.host.audio_rows(&app.settings.audio.excluded_apps);
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row.checked), "todas marcadas");
    assert_eq!(
        app.host.game_capture(&app.settings.audio.excluded_apps),
        GameCapture::Apps(AppFilter::AllExcept(Vec::new()))
    );
    app.update(Message::Host(Msg::AppAudio(
        "Discord.exe".into(),
        "Discord".into(),
        false,
    )));
    assert_eq!(app.flush_settings(), Some(Effect::SaveSettings));
    assert_eq!(app.settings.audio.excluded_apps[0].key, "discord.exe");
    app.update(Message::Host(Msg::Target(TargetOption(window(
        8,
        "Navegador",
        Some("firefox.exe"),
    )))));
    app.update(Message::Host(Msg::Target(TargetOption(game.clone()))));
    let rows = app.host.audio_rows(&app.settings.audio.excluded_apps);
    assert_eq!(
        rows.iter()
            .filter(|row| !row.checked)
            .map(|row| row.key.as_str())
            .collect::<Vec<_>>(),
        ["discord.exe"]
    );
    let effects = app.update(Message::Host(Msg::Start));
    assert_eq!(
        effects[0],
        Effect::StartHost(HostRequest {
            source: SourceChoice::App,
            share: ShareChoice {
                kind: ShareKind::App,
                target: Some(game),
                restore_token: None,
            },
            input_token: None,
            audio: GameCapture::Apps(AppFilter::AllExcept(vec!["discord.exe".into()])),
            voice: app.settings.audio.host_voice,
            guests_muted: false,
        })
    );
}
