use super::*;

#[test]
fn the_sections_come_in_their_order() {
    let labels: Vec<&str> = SettingsPage::ALL.iter().map(|page| page.label()).collect();
    assert_eq!(
        labels,
        [
            "Help and diagnostics",
            "Server and network",
            "Audio and voice",
            "Video",
            "Room",
            "Notifications",
            "Controllers",
            "Keyboard shortcuts",
            "Appearance",
            "About",
        ]
    );
    assert_eq!(SettingsPage::default(), SettingsPage::Help);
    let mut app = open(SettingsPage::Network);
    for page in SettingsPage::ALL {
        app.update(Message::Settings(Msg::Page(page)));
        assert_eq!(app.settings_page.page, page);
        let _ = view(&app);
    }
}

#[test]
fn a_wide_control_goes_below_its_text_only_when_there_is_no_room() {
    let text_min = Density::Setting.text_min();
    for control in [44.0, DEVICE_SELECT_WIDTH, TONE_SELECT_WIDTH + 110.0] {
        assert!(beside::fits(800.0, control, text_min), "{control}");
    }
    assert!(beside::fits(390.0, 44.0, text_min), "a switch always fits");
    assert!(!beside::fits(390.0, DEVICE_SELECT_WIDTH, text_min));
    assert!(beside::fits(100.0, 0.0, text_min));
    assert!(Density::Table.text_min() < text_min);
    assert!(Density::Table.padding().top < Density::Setting.padding().top);
}

#[test]
fn the_auto_update_switch_says_why_it_cannot_be_changed() {
    use crate::update::{Package, Updater};

    if crate::update::disabled_by_env() {
        return;
    }
    let mut app = open(SettingsPage::About);
    app.settings.updates.check = true;
    app.update.updater = Updater::new(Channel::Package(Package::WindowsZip), true);
    assert_eq!(AutoBlocked::of(&app), None, "it can be touched: no reason");
    for (channel, why) in [
        (Channel::Notice(NoticeOnly::Msix), AutoBlocked::Msix),
        (
            Channel::Notice(NoticeOnly::Unpackaged),
            AutoBlocked::Unpackaged,
        ),
    ] {
        app.update.updater = Updater::new(channel, true);
        assert_eq!(AutoBlocked::of(&app), Some(why));
    }
    app.settings.updates.check = false;
    assert_eq!(AutoBlocked::of(&app), Some(AutoBlocked::NoChecks));
    app.update.updater = Updater::new(Channel::Flatpak, true);
    assert_eq!(AutoBlocked::of(&app), Some(AutoBlocked::NoChecks));
    let reasons = AutoBlocked::ALL.map(AutoBlocked::reason);
    for (index, reason) in reasons.iter().enumerate() {
        assert!(!reason.is_empty());
        assert!(!reasons[..index].contains(reason), "{reason}");
    }
    let _ = view(&app);
}

#[test]
fn offline_the_relay_usage_reads_as_the_last_known() {
    use coroom_transport::proto::api::Usage;

    let mut app = open(SettingsPage::Network);
    app.account = Some(crate::ui::app::tests::account());
    let (summary, stale, fraction) = relay_reading(&app);
    assert_eq!(summary, t!("settings-relay-querying"));
    assert_eq!(
        stale.as_deref(),
        Some(t!("settings-relay-without-connection"))
    );
    assert_eq!(fraction, None);
    app.usage = Some(Usage {
        month: "2026-10".to_owned(),
        bytes: 1_000_000_000,
        quota_bytes: Some(4_000_000_000),
        relay_enabled: true,
        days: Vec::new(),
    });
    let (summary, stale, fraction) = relay_reading(&app);
    let stale = stale.expect("with figures there is an offline sentence");
    assert!(stale.ends_with(&summary), "{stale}");
    assert_ne!(stale, summary);
    assert_eq!(fraction, Some(0.25));
    if let Some(usage) = &mut app.usage {
        usage.relay_enabled = false;
    }
    assert_eq!(relay_reading(&app).1, None);
    app.server_status.online = Some(false);
    let _ = view(&app);
}

#[test]
fn the_marked_swatch_is_the_accent_in_use() {
    let mut app = open(SettingsPage::Appearance);
    assert_eq!(app.settings.appearance.accent, "system");
    assert_eq!(chosen_accent(&app), None);
    app.update(Message::Settings(Msg::Accent(Accent::Green.key())));
    assert_eq!(chosen_accent(&app), Some(Accent::Green));
    app.update(Message::Settings(Msg::Accent("purple".to_owned())));
    assert_eq!(chosen_accent(&app), Some(Accent::Purple));
    let _ = view(&app);
    app.update(Message::Settings(Msg::Accent("system".to_owned())));
    assert_eq!(chosen_accent(&app), None);
}

#[test]
fn every_setting_has_one_name() {
    assert_eq!(t!("settings-output"), "Output");
    assert_eq!(t!("settings-microphone"), "Microphone");
    assert_eq!(Applies::NextRoom.label(), Some("Next room"));
    assert_eq!(Applies::Now.label(), None, "instant settings carry no mark");
    assert_eq!(
        Applies::of_video(VideoOption::Resolution),
        Applies::Now,
        "Advanced items carry the tag of when they apply in the room"
    );
    assert_eq!(Applies::of_video(VideoOption::Hdr), Applies::NextRoom);
}

#[test]
fn video_and_game_audio_apply_in_the_open_room() {
    let mut app = open(SettingsPage::Audio);
    in_a_room(&mut app);
    assert_eq!(
        app.update(Message::Settings(Msg::GameVolume(60))),
        [Effect::SetGameGain {
            gain: voice_gain(60)
        }]
    );
    assert_eq!(app.guest.as_ref().map(|guest| guest.game_volume), Some(60));
    assert_eq!(app.settings.audio.game_volume, 60);
    app.update(Message::Settings(Msg::GameVolumeDone));
    assert!(app.flush_settings().is_some(), "it is saved on release");
    let effects = app.update(Message::Settings(Msg::SoftwareDecoder(true)));
    assert!(
        effects.contains(&Effect::SetSoftwareDecoder(true)),
        "{effects:?}"
    );
    assert_eq!(app.settings.video.decoder, DecoderChoice::Software);
    app.update(Message::Settings(Msg::SoftwareDecoder(false)));
    assert_eq!(app.settings.video.decoder, DecoderChoice::Auto);
}

#[test]
fn the_codec_hints_match_share() {
    let support = VideoSupport {
        yuv444: vec![(Codec::Hevc, "HEVC (NVENC)".to_owned())],
        hdr10: vec![],
        decode_yuv444: vec![],
        decode_hdr10: vec![],
        hdr_display: Some(false),
    };
    let mut app = open(SettingsPage::Video);
    app.video_support = Some(support.clone());
    for (choice, codec) in [
        (CodecChoice::Auto, None),
        (CodecChoice::Av1, Some(Codec::Av1)),
        (CodecChoice::Hevc, Some(Codec::Hevc)),
    ] {
        app.settings.video.codec = choice;
        assert_eq!(chroma_hint(Some(&support), codec), host::chroma_hint(&app));
        assert_eq!(hdr_hint(Some(&support), codec), host::hdr_hint(&app));
    }
}
