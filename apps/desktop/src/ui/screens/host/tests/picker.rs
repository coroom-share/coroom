use super::*;

#[test]
fn the_system_picker_choice_is_shown_and_reused_when_starting() {
    let mut app = app();
    app.update(Message::Navigate(Page::Host));
    app.update(Message::Event(Event::ShareOptions(ShareOptions {
        source: SourceChoice::Screen,
        targets: Vec::new(),
        targets_error: None,
        apps: Ok(Vec::new()),
    })));
    assert!(app.host.system_picks());
    assert_eq!(
        app.update(Message::Host(Msg::Pick)),
        [Effect::PickShare(SourceChoice::Screen)]
    );
    assert!(
        app.update(Message::Host(Msg::Pick)).is_empty(),
        "un solo selector a la vez"
    );
    let monitor = CaptureTarget::Monitor {
        id: 0,
        name: "2560 × 1440".to_owned(),
    };
    app.update(Message::Event(Event::SharePicked(
        SourceChoice::Screen,
        Ok(Some(PickedShare {
            target: monitor.clone(),
            restore_token: Some("token".to_owned()),
        })),
    )));
    assert!(!app.host.picking);
    assert_eq!(picked_label(&monitor), "Monitor · 2560 × 1440");
    let effects = app.update(Message::Host(Msg::Start));
    let Effect::StartHost(request) = &effects[0] else {
        panic!("se esperaba abrir la sala: {effects:?}");
    };
    assert_eq!(request.share.target, Some(monitor));
    assert_eq!(request.share.restore_token.as_deref(), Some("token"));
}

#[test]
fn changing_the_source_forgets_the_picked_target() {
    let mut app = app();
    app.update(Message::Navigate(Page::Host));
    app.host.picked = Some(PickedShare {
        target: CaptureTarget::Monitor {
            id: 0,
            name: String::new(),
        },
        restore_token: None,
    });
    app.update(Message::Host(Msg::Mode(ShareMode::Window)));
    assert_eq!(app.host.picked, None);
    app.update(Message::Event(Event::SharePicked(
        SourceChoice::Screen,
        Ok(Some(PickedShare {
            target: CaptureTarget::Monitor {
                id: 0,
                name: String::new(),
            },
            restore_token: None,
        })),
    )));
    assert_eq!(
        app.host.picked, None,
        "una respuesta para otra fuente no vale"
    );
}

#[test]
fn the_saved_portal_permission_goes_with_the_request_and_is_kept_up_to_date() {
    let mut app = app();
    app.update(Message::Navigate(Page::Host));
    app.host
        .restore_tokens
        .set(ShareKind::Screen, Some("guardado".to_owned()));
    let effects = app.update(Message::Host(Msg::Start));
    let Effect::StartHost(request) = &effects[0] else {
        panic!("se esperaba abrir la sala: {effects:?}");
    };
    assert_eq!(request.share.kind, ShareKind::Screen);
    assert_eq!(
        request.share.restore_token.as_deref(),
        Some("guardado"),
        "sin selector, va el token guardado: el portal no pregunta"
    );
    let effects = app.update(Message::Event(Event::ShareRestoreToken(
        ShareKind::Screen,
        Some("renovado".to_owned()),
    )));
    assert!(
        matches!(&effects[..], [Effect::SaveRestoreTokens(tokens)]
            if tokens.get(ShareKind::Screen) == Some("renovado")
                && tokens.get(ShareKind::App).is_none()),
        "{effects:?}"
    );
    assert_eq!(
        app.host.share_choice().restore_token.as_deref(),
        Some("renovado")
    );
    assert!(
        app.update(Message::Event(Event::ShareRestoreToken(
            ShareKind::Screen,
            Some("renovado".to_owned()),
        )))
        .is_empty()
    );
    let effects = app.update(Message::Event(Event::ShareRestoreToken(
        ShareKind::App,
        Some("ventana".to_owned()),
    )));
    assert!(
        matches!(&effects[..], [Effect::SaveRestoreTokens(tokens)]
            if tokens.get(ShareKind::Screen) == Some("renovado")
                && tokens.get(ShareKind::App) == Some("ventana")),
        "{effects:?}"
    );
    let effects = app.update(Message::Event(Event::ShareRestoreToken(
        ShareKind::Screen,
        None,
    )));
    assert!(
        matches!(&effects[..], [Effect::SaveRestoreTokens(tokens)]
            if tokens.get(ShareKind::Screen).is_none()
                && tokens.get(ShareKind::App) == Some("ventana")),
        "{effects:?}"
    );
    assert_eq!(app.host.share_choice().restore_token, None);
}

#[test]
fn the_token_of_the_picker_is_saved_and_the_latest_one_wins() {
    let mut app = app();
    app.update(Message::Navigate(Page::Host));
    let monitor = CaptureTarget::Monitor {
        id: 0,
        name: "2560 × 1440".to_owned(),
    };
    let effects = app.update(Message::Event(Event::SharePicked(
        SourceChoice::Screen,
        Ok(Some(PickedShare {
            target: monitor,
            restore_token: Some("elegido".to_owned()),
        })),
    )));
    assert!(
        matches!(&effects[..], [Effect::SaveRestoreTokens(tokens)]
            if tokens.get(ShareKind::Screen) == Some("elegido")),
        "lo elegido en el selector se recuerda para la próxima ejecución: {effects:?}"
    );
    assert_eq!(
        app.host.share_choice().restore_token.as_deref(),
        Some("elegido")
    );
    app.update(Message::Event(Event::ShareRestoreToken(
        ShareKind::Screen,
        Some("renovado".to_owned()),
    )));
    assert_eq!(
        app.host.share_choice().restore_token.as_deref(),
        Some("renovado")
    );
    assert_eq!(
        app.host
            .picked
            .as_ref()
            .and_then(|picked| picked.restore_token.as_deref()),
        Some("elegido"),
        "lo elegido en pantalla no cambia"
    );
}
