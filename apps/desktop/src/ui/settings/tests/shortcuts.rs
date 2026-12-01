use super::*;

#[test]
fn shortcuts_must_be_distinct_letters() {
    assert!(Shortcuts::default().is_valid());
    let repeated = Shortcuts {
        stats: 'g',
        ..Shortcuts::default()
    };
    assert!(!repeated.is_valid());
    let symbol = Shortcuts {
        mic: '1',
        ..Shortcuts::default()
    };
    assert!(!symbol.is_valid());
    let mut settings = Settings::default();
    settings.input.shortcuts = repeated;
    assert_eq!(settings.sanitized().input.shortcuts, Shortcuts::default());
}

#[test]
fn the_release_shortcut_takes_a_free_letter_in_old_settings() {
    let old: Settings =
        toml::from_str("[input.shortcuts]\nchat = \"R\"\nstats = \"K\"\n").expect("read");
    let shortcuts = old.sanitized().input.shortcuts;
    assert_eq!(shortcuts.chat, 'R');
    assert_eq!(shortcuts.stats, 'K');
    assert_ne!(shortcuts.release, 'R');
    assert!(shortcuts.is_valid(), "{shortcuts:?}");
    assert_eq!(
        Settings::default().sanitized().input.shortcuts.release,
        'R',
        "without a clash, the default"
    );
}

#[test]
fn the_video_shortcut_takes_a_free_letter_in_old_settings() {
    let old: Settings = toml::from_str("[input.shortcuts]\nchat = \"I\"\n").expect("read");
    let shortcuts = old.sanitized().input.shortcuts;
    assert_eq!(shortcuts.chat, 'I');
    assert_ne!(shortcuts.video, 'I');
    assert!(shortcuts.is_valid(), "{shortcuts:?}");
    assert_eq!(Settings::default().sanitized().input.shortcuts.video, 'I');
    let old: Settings = toml::from_str("[input.shortcuts]\nmic = \"K\"\n").expect("read");
    assert_eq!(old.sanitized().input.shortcuts.video, 'I');
}

#[test]
fn servers_keep_the_last_one_first() {
    let mut settings = Settings::default();
    let entry = |url: &str| ServerEntry {
        url: url.into(),
        fingerprint: None,
        tcp_port: None,
        username: None,
    };
    settings.remember_server(entry("https://a.example.com"));
    settings.remember_server(entry("https://b.example.com"));
    settings.remember_server(entry("https://a.example.com"));
    let urls: Vec<&str> = settings.servers.iter().map(|s| s.url.as_str()).collect();
    assert_eq!(urls, ["https://a.example.com", "https://b.example.com"]);
    settings.forget_server("https://a.example.com");
    assert_eq!(settings.servers.len(), 1);
}
