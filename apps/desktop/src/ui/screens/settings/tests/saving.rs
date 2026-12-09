use super::*;

#[test]
fn forgetting_the_share_permission_clears_the_tokens_file() {
    use coroom_session::capture::ShareKind;

    let mut app = open(SettingsPage::Room);
    app.host
        .restore_tokens
        .set(ShareKind::App, Some("ventana".to_owned()));
    let effects = app.update(Message::Settings(Msg::ForgetSharePermission));
    assert!(
        matches!(&effects[..], [Effect::SaveRestoreTokens(tokens)] if tokens.is_empty()),
        "without tokens, saving deletes the file: {effects:?}"
    );
    assert!(app.host.restore_tokens.is_empty());
    assert!(
        app.flush_settings().is_none(),
        "not a setting: settings.toml is not touched"
    );
}

#[test]
fn every_change_is_saved_after_a_delay() {
    let mut app = open(SettingsPage::Network);
    let change = |app: &mut App, msg: Msg| {
        let effects = app.update(Message::Settings(msg));
        assert!(effects.is_empty(), "{effects:?}");
    };
    change(&mut app, Msg::ForceRelay(true));
    assert!(app.settings.network.force_relay);
    change(&mut app, Msg::PortMapping(false));
    assert!(!app.settings.network.port_mapping);
    change(&mut app, Msg::Port("47000".into()));
    assert_eq!(app.settings.network.local_port, 47_000);
    change(&mut app, Msg::Port("80".into()));
    assert!(
        app.settings_page.port_error.is_some(),
        "no privileged ports"
    );
    assert_eq!(app.settings.network.local_port, 47_000);
    change(&mut app, Msg::Port(String::new()));
    assert_eq!(app.settings.network.local_port, 0);
    change(&mut app, Msg::HostVoice(false));
    assert!(!app.settings.audio.host_voice);
    change(&mut app, Msg::PushToTalk(true));
    assert_eq!(app.settings.audio.voice_mode, VoiceMode::PushToTalk);
    change(&mut app, Msg::PushToTalk(false));
    assert_eq!(app.settings.audio.voice_mode, VoiceMode::Activity);
    change(&mut app, Msg::NoiseSuppression(false));
    assert!(!app.settings.audio.noise_suppression);
    change(&mut app, Msg::NoiseQuality(NoiseQuality::Maximum));
    assert_eq!(app.settings.audio.noise_quality, NoiseQuality::Maximum);
    change(&mut app, Msg::Speaker(choice(Some("usb".into()), "USB")));
    assert_eq!(app.settings.audio.speaker.as_deref(), Some("usb"));
    change(&mut app, Msg::Microphone(choice(None, "Sistema")));
    assert_eq!(app.settings.audio.microphone, None);
    change(&mut app, Msg::GuestsMuted(true));
    assert!(app.settings.room.guests_muted);
    change(&mut app, Msg::NotificationVolume(40));
    assert_eq!(app.settings.notifications.volume, 40);
    change(&mut app, Msg::ChatNotifications(false));
    assert!(!app.settings.room.chat_notifications);
    change(&mut app, Msg::ChatBubbles(false));
    assert!(!app.settings.room.chat_bubbles);
    assert!(
        app.settings.room.talking_overlay,
        "who speaks shows by default"
    );
    change(&mut app, Msg::TalkingOverlay(false));
    assert!(!app.settings.room.talking_overlay);
    change(&mut app, Msg::GameVolume(250));
    assert_eq!(
        app.settings.audio.game_volume, MAX_VOICE_VOLUME,
        "without a room it is only saved (and at most the maximum)"
    );
    change(&mut app, Msg::Vsync(true));
    assert!(app.settings.video.vsync);
    assert!(app.settings.notifications.interface_sounds, "on by default");
    change(&mut app, Msg::InterfaceSounds(false));
    assert!(!app.settings.notifications.interface_sounds);
    change(&mut app, Msg::PreferredSlot(choice(2, "Ranura 2")));
    assert_eq!(app.settings.input.preferred_slot, 2);
    change(&mut app, Msg::Theme(ThemeChoice::Dark));
    assert_eq!(
        app.theme.mode(),
        coroom_ui::theme::Mode::Dark,
        "the theme changes at once"
    );
    change(&mut app, Msg::Accent("purple".into()));
    assert_eq!(app.theme.palette.accent, Accent::Purple);
    assert!(!app.motion().is_reduced());
    change(&mut app, Msg::Motion(MotionChoice::Reduced));
    assert!(app.motion().is_reduced(), "motion changes at once");
    change(&mut app, Msg::UpdateInterval(choice(168, "Semana")));
    assert_eq!(app.settings.updates.interval_hours, 168);
    change(&mut app, Msg::UpdateChecks(false));
    assert!(!app.settings.updates.check);
    app.now += Duration::from_secs(5);
    let effects = app.update(Message::Tick);
    assert_eq!(
        effects
            .iter()
            .filter(|effect| **effect == Effect::SaveSettings)
            .count(),
        1,
        "{effects:?}"
    );
}

#[test]
fn accent_names_come_from_the_catalog() {
    let mut app = open(SettingsPage::Appearance);
    app.system.accent = Some(Accent::Teal);
    let teal = t!("settings-accent-teal").to_lowercase();
    let hint = system_accent(&app);
    assert_eq!(hint, t!("settings-accent-system", valor = teal));
    assert!(!hint.contains("portal"), "{hint}");
    app.system.accent = None;
    let blue = t!("settings-accent-blue").to_lowercase();
    assert_eq!(
        system_accent(&app),
        t!("settings-accent-system-default", valor = blue)
    );
    assert_eq!(accent_name(Accent::Green), t!("settings-accent-green"));
}
