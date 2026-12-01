use super::*;

#[test]
fn the_sign_in_form_validates_before_asking_the_server() {
    let mut app = app();
    app.login.server = Some(ServerEntry {
        url: "https://coroom.example.com".into(),
        fingerprint: None,
        tcp_port: None,
        username: None,
    });
    app.login.step = Step::SignIn;
    assert!(app.update(Message::Login(Msg::Submit)).is_empty());
    assert!(app.login.errors.username.is_some() && app.login.errors.password.is_some());
    app.update(Message::Login(Msg::Username("ana".into())));
    app.update(Message::Login(Msg::Password("change-me-please".into())));
    let effects = app.update(Message::Login(Msg::Submit));
    assert!(
        matches!(&effects[..], [Effect::SignIn { username, invitation: None, .. }] if username == "ana")
    );
    assert!(app.login.busy);
    assert!(app.update(Message::Login(Msg::Submit)).is_empty(), "once");
    app.update(Message::Event(Event::SignedIn(Err(
        "wrong username or password".into(),
    ))));
    assert!(!app.login.busy);
    assert_eq!(
        app.login.error,
        Some(t!(
            "login-could-not-sign-in",
            err = "wrong username or password"
        ))
    );
    app.update(Message::Login(Msg::ToggleInvitation));
    app.update(Message::Login(Msg::Password("short".into())));
    app.update(Message::Login(Msg::Username("ana garcía".into())));
    assert!(app.update(Message::Login(Msg::Submit)).is_empty());
    let errors = &app.login.errors;
    assert!(errors.code.is_some() && errors.password.is_some() && errors.username.is_some());
    app.update(Message::Login(Msg::Username("ana".into())));
    app.update(Message::Login(Msg::Code("ABCD-EFGH-JKLM".into())));
    app.update(Message::Login(Msg::Password("change-me-please".into())));
    app.update(Message::Login(Msg::Password2("change-me-pleasx".into())));
    assert!(app.update(Message::Login(Msg::Submit)).is_empty());
    assert!(app.login.errors.password2.is_some());
    app.update(Message::Login(Msg::Password2("change-me-please".into())));
    let effects = app.update(Message::Login(Msg::Submit));
    assert!(matches!(
        &effects[..],
        [Effect::SignIn { invitation: Some((code, None)), .. }] if code == "ABCD-EFGH-JKLM"
    ));
}

#[test]
fn signing_in_opens_home_and_remembers_the_server() {
    let mut app = app();
    let server = ServerEntry {
        url: "https://coroom.example.com".into(),
        fingerprint: None,
        tcp_port: None,
        username: None,
    };
    let effects = app.update(Message::Event(Event::SignedIn(Ok(
        crate::ui::app::AccountInfo {
            server,
            username: "ana".into(),
            display_name: "Ana".into(),
            user_id: 2,
            device: "Laptop".into(),
            fingerprint: "ab".repeat(32),
            avatar: None,
        },
    ))));
    assert_eq!(app.screen, Screen::Main);
    assert!(effects.contains(&Effect::SaveSettings) && effects.contains(&Effect::StartLobby));
    assert_eq!(app.settings.servers[0].username.as_deref(), Some("ana"));
    assert!(
        app.login.password.is_empty(),
        "the password does not stay in memory"
    );
}

#[test]
fn switching_server_keeps_the_account_and_back_returns_to_it() {
    let mut app = app();
    signed_in(&mut app, "https://coroom.example.com");
    app.update(Message::SwitchServer);
    assert_eq!((app.screen, app.login.step), (Screen::Login, Step::Servers));
    assert!(app.account.is_some(), "switching server does not sign out");
    let effects = update(&mut app, Msg::StayHere);
    assert_eq!(app.screen, Screen::Main);
    assert_eq!(effects, [Effect::StartLobby]);
    app.update(Message::SwitchServer);
    let effects = update(&mut app, Msg::Choose("https://coroom.example.com".into()));
    assert_eq!(app.screen, Screen::Main);
    assert_eq!(effects, [Effect::StartLobby]);
}

#[test]
fn a_wait_can_be_cancelled_and_its_late_answer_is_dropped() {
    let mut app = app();
    app.login.server = Some(ServerEntry {
        url: "https://coroom.example.com".into(),
        fingerprint: None,
        tcp_port: None,
        username: None,
    });
    app.login.step = Step::SignIn;
    app.update(Message::Login(Msg::Username("ana".into())));
    app.update(Message::Login(Msg::Password("change-me-please".into())));
    assert_eq!(app.update(Message::Login(Msg::Submit)).len(), 1);
    assert!(app.login.busy);
    assert!(app.update(Message::Login(Msg::CancelWait)).is_empty());
    assert!(!app.login.busy);
    assert_eq!(app.login.step, Step::SignIn);
    app.update(Message::Login(Msg::CancelWait));
    assert_eq!(app.login.abandoned, 1);
    let effects = app.update(Message::Event(Event::SignedIn(Err("tarde".into()))));
    assert!(effects.is_empty());
    assert_eq!(app.login.error, None);
    assert_eq!(app.screen, Screen::Login);
    assert_eq!(app.login.abandoned, 0);
    app.login.step = Step::Servers;
    app.login.restoring = true;
    app.update(Message::Login(Msg::CancelWait));
    assert!(!app.login.restoring);
    app.update(Message::Event(Event::NoSavedSession));
    assert_eq!(
        app.login.step,
        Step::AddServer,
        "without servers, to adding one"
    );
    app.login.busy = true;
    app.update(Message::Event(Event::SignedIn(Err("no".into()))));
    assert_eq!(
        app.login.error,
        Some(t!("login-could-not-sign-in", err = "no"))
    );
}

#[test]
fn choosing_another_server_resumes_its_saved_session_first() {
    let mut app = app();
    signed_in(&mut app, "https://otro.example.com");
    signed_in(&mut app, "https://coroom.example.com");
    app.update(Message::SwitchServer);
    let effects = update(&mut app, Msg::Choose("https://otro.example.com".into()));
    assert!(
        matches!(&effects[..], [Effect::Resume(server)] if server.url == "https://otro.example.com"),
        "{effects:?}"
    );
    assert!(app.login.restoring, "it shows the session being restored");
    assert!(app.animating());
    assert_eq!(silent_seconds(&app.login, app.now), None);
    let later = app.now + std::time::Duration::from_secs(4);
    assert_eq!(silent_seconds(&app.login, later), Some(4));
    on_event(&mut app, Event::NoSavedSession);
    assert_eq!(app.login.step, Step::SignIn);
    assert!(!app.login.restoring);
    assert_eq!(app.login.username, "ana");
    assert_eq!(silent_seconds(&app.login, later), None);
}
