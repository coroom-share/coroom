use super::*;

#[test]
fn removing_a_server_asks_first_and_then_forgets_its_session() {
    let mut app = app();
    for url in ["https://a.example.com", "https://b.example.com"] {
        app.settings.remember_server(ServerEntry {
            url: url.to_owned(),
            fingerprint: None,
            tcp_port: None,
            username: Some("ana".to_owned()),
        });
    }
    let effects = app.update(Message::Login(Msg::Forget(
        "https://a.example.com".to_owned(),
    )));
    assert!(effects.is_empty());
    assert!(matches!(
        &app.dialog,
        Some(crate::ui::app::Dialog::ForgetServer { host, .. }) if host == "a.example.com"
    ));
    assert_eq!(app.settings.servers.len(), 2);
    let effects = app.update(Message::ConfirmDialog);
    assert_eq!(
        app.settings
            .servers
            .iter()
            .map(|server| server.url.as_str())
            .collect::<Vec<_>>(),
        ["https://b.example.com"]
    );
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::ForgetCredentials(url) if url == "https://a.example.com")),
        "{effects:?}"
    );
    assert!(effects.iter().any(|e| matches!(e, Effect::SaveSettings)));
}

#[test]
fn adding_a_self_signed_server_needs_trust() {
    let mut app = app();
    assert_eq!(
        app.login.step,
        Step::AddServer,
        "without servers, one is added"
    );
    app.update(Message::Login(Msg::Url("coroom.example.com".into())));
    let effects = app.update(Message::Login(Msg::Check));
    assert_eq!(
        effects,
        [Effect::Probe {
            url: "https://coroom.example.com".into(),
            tcp_port: None
        }]
    );
    assert!(app.login.probe.is_checking());
    app.update(Message::Event(Event::Probed {
        url: "https://otro.example.com".into(),
        result: Ok(probe(true)),
    }));
    assert!(app.login.probe.is_checking());
    app.update(Message::Event(Event::Probed {
        url: "https://coroom.example.com".into(),
        result: Ok(probe(true)),
    }));
    app.update(Message::Login(Msg::Continue));
    assert_eq!(
        app.login.step,
        Step::AddServer,
        "without trust it does not go on"
    );
    app.update(Message::Login(Msg::Trust));
    app.update(Message::Login(Msg::Continue));
    assert_eq!(app.login.step, Step::SignIn);
    assert_eq!(
        app.login
            .server
            .as_ref()
            .and_then(|s| s.fingerprint.clone()),
        Some("ab".repeat(32)),
        "the trusted fingerprint is pinned"
    );
}
