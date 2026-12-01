use super::*;

#[test]
fn the_server_badge_shows_host_and_rtt() {
    let mut app = app();
    app.account = Some(AccountInfo {
        server: ServerEntry {
            url: "https://coroom.example.com".to_owned(),
            fingerprint: None,
            tcp_port: None,
            username: None,
        },
        username: "ana".into(),
        display_name: "Ana".into(),
        user_id: 1,
        device: "pc".into(),
        fingerprint: String::new(),
        avatar: None,
    });
    assert_eq!(app.server_badge_text(), "coroom.example.com · checking…");
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: Some(12.4),
        online: true,
    }));
    assert_eq!(app.server_badge_text(), "coroom.example.com · 12 ms");
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: None,
        online: false,
    }));
    assert_eq!(app.server_badge_text(), "coroom.example.com · offline");
    assert_eq!(
        app.server_tone(),
        Tone::Neutral,
        "offline is neutral, never red"
    );
    app.update.protocol = Some((
        "coroom.example.com".to_owned(),
        ProtocolGap::ClientOlder {
            server: 2,
            client: 1,
        },
    ));
    assert_eq!(
        app.server_badge_text(),
        "coroom.example.com · incompatible version"
    );
    assert_eq!(app.server_tone(), Tone::Warning);
    app.update.protocol = None;
    assert_eq!(
        app.server_status.rtt_ms,
        Some(12.4),
        "the last RTT is remembered"
    );
}

#[test]
fn nothing_redraws_at_rest() {
    let mut app = app();
    assert!(!app.animating());
    assert_eq!(app.next_tick(), None);
    let shown_at = app.now;
    app.toast(Tone::Info, "hello");
    assert!(app.animating(), "the toast enters animated");
    assert_eq!(
        app.next_tick(),
        Some(shown_at + coroom_ui::tokens::motion::TOAST),
        "while animating, the next deadline is still the app's"
    );
    app.now += Duration::from_millis(300);
    assert!(!app.animating(), "already in: nothing moves");
}

#[test]
fn toasts_expire() {
    let mut app = app();
    app.toast(Tone::Info, "hello");
    assert_eq!(app.toasts.len(), 1);
    assert!(app.next_tick().is_some());
    app.now += coroom_ui::tokens::motion::TOAST + Duration::from_millis(1);
    app.update(Message::Tick);
    assert!(
        app.toasts[0].leaving_at.is_some() && app.animating(),
        "when it expires it leaves animated"
    );
    assert_eq!(app.next_tick(), Some(app.now + app.toast_exit()));
    app.now += app.toast_exit();
    app.update(Message::Tick);
    assert!(app.toasts.is_empty());
    app.settings.appearance.motion = crate::ui::settings::MotionChoice::Reduced;
    app.system.animation_factor = Some(0.0);
    app.toast(Tone::Info, "bye");
    app.now += coroom_ui::tokens::motion::TOAST;
    app.update(Message::Tick);
    assert!(app.toasts.is_empty(), "{:?}", app.toasts);
    app.system.animation_factor = None;
    app.settings.appearance.motion = crate::ui::settings::MotionChoice::System;
    for n in 0..5 {
        app.toast(Tone::Info, format!("{n}"));
    }
    assert_eq!(app.toasts.len(), 3, "at most three at once");
}

#[test]
fn invitations_replace_the_previous_one_of_the_same_friend() {
    let mut app = app();
    let invite = |code: &str| {
        Message::Event(Event::Invited(Invitation {
            from_user: 7,
            from_name: "Bea".into(),
            code: code.into(),
        }))
    };
    app.update(invite("AAAAAA"));
    app.update(invite("BBBBBB"));
    assert_eq!(app.invitations.len(), 1);
    assert_eq!(app.invitations[0].code, "BBBBBB");
}

#[test]
fn hosts_of_urls() {
    assert_eq!(
        host_of("https://coroom.example.com:4433/x"),
        "coroom.example.com:4433"
    );
    assert_eq!(host_of("coroom.example.com"), "coroom.example.com");
}
