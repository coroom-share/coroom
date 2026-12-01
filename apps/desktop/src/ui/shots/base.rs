use super::*;

pub(crate) fn server_entry() -> ServerEntry {
    ServerEntry {
        url: SERVER.to_owned(),
        fingerprint: None,
        tcp_port: None,
        username: Some("ana".to_owned()),
    }
}

pub(crate) fn base(mode: Mode, fonts: Fonts) -> App {
    let mut settings = Settings::default();
    settings.appearance.theme = match mode {
        Mode::Light => ThemeChoice::Light,
        Mode::Dark => ThemeChoice::Dark,
    };
    settings.servers = vec![
        server_entry(),
        ServerEntry {
            url: "https://juegos.example.org".to_owned(),
            fingerprint: Some("3fa1".repeat(16)),
            tcp_port: Some(8443),
            username: Some("ana".to_owned()),
        },
    ];
    settings.peers = vec![KnownPeer {
        name: "Bea".to_owned(),
        fingerprint: "b7".repeat(32),
        safety_number: safety().to_string(),
    }];
    let system = SystemAppearance {
        mode: Some(mode),
        accent: None,
        font: Some("Inter 11".to_owned()),
        reduced_motion: None,
        animation_factor: None,
        source: "portal Settings",
    };
    let now = Instant::now();
    let mut app = App::new(settings, system, fonts, now);
    app.login = login::State::new(&app.settings);
    for (name, colors) in SAMPLE_AVATARS {
        if let Some(version) = sample_avatar(name) {
            app.avatars.insert(version, sample_avatar_image(colors));
        }
    }
    app
}

pub(crate) fn sample(en: &'static str, es: &'static str) -> &'static str {
    match crate::l10n::system_language() {
        "es" => es,
        _ => en,
    }
}
