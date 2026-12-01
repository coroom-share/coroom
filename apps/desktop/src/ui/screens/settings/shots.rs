use std::time::Duration;

use coroom_transport::proto::api::{Device, Devices, Usage};

use super::SettingsPage;
use crate::ui::app::{App, AudioDevice, Event, Load, Message, Page};
use crate::ui::screens::updates::shots as updates;
use crate::ui::settings::KnownPeer;
use crate::ui::shots::{Builder, signed_in, unix_ago};

pub(crate) fn settings_page(app: &mut App, page: SettingsPage) {
    signed_in(app, Page::Settings);
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: Some(12.0),
        online: true,
    }));
    let day = Duration::from_secs(86_400);
    app.settings_page.page = page;
    app.settings_page.devices = Load::Loaded(Devices {
        current: Some(1),
        devices: vec![
            Device {
                id: 1,
                name: crate::ui::shots::sample("Ana’s laptop", "Portátil de Ana").to_owned(),
                fingerprint: "a1".repeat(32),
                created_at: unix_ago(day * 90),
                last_seen_at: unix_ago(Duration::from_secs(60)),
            },
            Device {
                id: 2,
                name: crate::ui::shots::sample("Living room desktop", "Sobremesa del salón")
                    .to_owned(),
                fingerprint: "c4".repeat(32),
                created_at: unix_ago(day * 40),
                last_seen_at: unix_ago(day * 3),
            },
        ],
    });
    app.settings_page.audio_devices = Load::Loaded(vec![
        AudioDevice {
            name: "usb-headset-mic".to_owned(),
            description: crate::ui::shots::sample(
                "Headset microphone",
                "Micrófono de los auriculares",
            )
            .to_owned(),
            input: true,
            default: true,
        },
        AudioDevice {
            name: "usb-headset".to_owned(),
            description: crate::ui::shots::sample("USB headset", "Auriculares USB").to_owned(),
            input: false,
            default: true,
        },
        AudioDevice {
            name: "builtin-speakers".to_owned(),
            description: "Altavoces integrados".to_owned(),
            input: false,
            default: false,
        },
    ]);
    app.settings_page.audio_refreshing = false;
    app.settings_page.audio_updated_at = Some(app.now - Duration::from_secs(1));
    app.settings_page.audio_answered_at = app.settings_page.audio_updated_at;
    app.settings.audio.speaker = Some("usb-headset".to_owned());
    app.settings.audio.microphone = Some("usb-headset-mic".to_owned());
    app.settings.updates.last_check = Some(crate::update::unix_now() - 3 * 3600);
    app.usage = Some(Usage {
        month: "2026-10".to_owned(),
        bytes: 12_400_000_000,
        quota_bytes: Some(50_000_000_000),
        relay_enabled: true,
        days: Vec::new(),
    });
    app.settings.peers = vec![KnownPeer {
        name: "Bea".to_owned(),
        fingerprint: "cd".repeat(32),
        safety_number: "12345 67890 13579 24680 11223 34455".to_owned(),
    }];
}

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("16-settings-server", |app| {
        settings_page(app, SettingsPage::Network);
        if let Some(account) = &mut app.account {
            account.server.fingerprint = Some(crate::ui::shots::SAMPLE_FINGERPRINT.to_owned());
        }
    }),
    ("16-settings-no-server", |app| {
        settings_page(app, SettingsPage::Network);
        app.update(Message::Event(Event::ServerStatus {
            rtt_ms: None,
            online: false,
        }));
    }),
    ("17-settings-audio", |app| {
        settings_page(app, SettingsPage::Audio);
        app.settings.audio.voice_mode = crate::ui::settings::VoiceMode::PushToTalk;
    }),
    ("17-settings-audio-test", |app| {
        settings_page(app, SettingsPage::Audio);
        app.update(Message::Settings(super::Msg::MicTestHear(true)));
        app.update(Message::Settings(super::Msg::MicTest(true)));
        app.update(Message::Event(Event::MicLevel(Ok(0.62))));
    }),
    ("17-settings-video", |app| {
        settings_page(app, SettingsPage::Video);
        app.settings.video.vsync = true;
    }),
    ("18-settings-room", |app| {
        settings_page(app, SettingsPage::Room)
    }),
    ("18-settings-notifications", |app| {
        use crate::ui::settings::{EventSound, SoundChoice};
        settings_page(app, SettingsPage::Notifications);
        let notifications = &mut app.settings.notifications;
        notifications.chat_message = EventSound {
            tone: SoundChoice::File,
            file: Some(std::path::PathBuf::from(
                "/home/example/Sonidos/campanita.ogg",
            )),
        };
        notifications.member_left.tone = SoundChoice::Off;
        app.settings_page.sound_error = Some((
            crate::ui::settings::SoundEvent::ChatMessage,
            "Ese WAV usa un formato que coroom no lee (vale PCM o coma flotante).".to_owned(),
        ));
    }),
    ("19-settings-shortcuts", |app| {
        settings_page(app, SettingsPage::Shortcuts);
        app.settings.input.shortcuts.chat = 'H';
        app.update(Message::Settings(super::Msg::Capture(
            super::Capture::Shortcut(1),
        )));
    }),
    ("20-settings-appearance", |app| {
        settings_page(app, SettingsPage::Appearance)
    }),
    ("20-settings-appearance-accent", |app| {
        settings_page(app, SettingsPage::Appearance);
        app.update(Message::Settings(super::Msg::Accent("green".to_owned())));
    }),
    ("21-settings-about", |app| {
        settings_page(app, SettingsPage::About)
    }),
    ("21-settings-about-up-to-date", |app| {
        settings_page(app, SettingsPage::About);
        updates::up_to_date(app);
    }),
    ("21-settings-about-checking", |app| {
        settings_page(app, SettingsPage::About);
        updates::checking(app);
    }),
    ("21-settings-about-downloading", |app| {
        settings_page(app, SettingsPage::About);
        updates::downloading(app);
    }),
    ("21-settings-about-paused", |app| {
        settings_page(app, SettingsPage::About);
        updates::paused(app);
    }),
    ("21-settings-about-ready", |app| {
        settings_page(app, SettingsPage::About);
        updates::ready(app, false);
    }),
    ("21-settings-about-msix", |app| {
        settings_page(app, SettingsPage::About);
        updates::msix(app);
    }),
];
