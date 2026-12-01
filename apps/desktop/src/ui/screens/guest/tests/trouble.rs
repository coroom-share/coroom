use super::*;
use coroom_session::remote::Trouble;

fn trouble(app: &mut App, trouble: Trouble, active: bool) {
    app.update(Message::Event(Event::Guest(SessionEvent::Trouble {
        trouble,
        active,
    })));
}

fn alert(app: &App) -> Option<Alert> {
    app.guest.as_ref().and_then(State::alert)
}

#[test]
fn the_room_messages_follow_the_session_troubles() {
    let mut app = watching();
    trouble(&mut app, Trouble::ConnectionLost, true);
    assert_eq!(alert(&app), Some(Alert::ConnectionLost));
    trouble(&mut app, Trouble::ConnectionLost, false);
    assert_eq!(alert(&app), None);
    trouble(
        &mut app,
        Trouble::AudioDeviceLost {
            output: true,
            fell_back: true,
        },
        true,
    );
    assert_eq!(alert(&app), Some(Alert::AudioLost { input: false }));
    trouble(
        &mut app,
        Trouble::AudioDeviceLost {
            output: true,
            fell_back: true,
        },
        false,
    );
    assert_eq!(alert(&app), None);
    trouble(&mut app, Trouble::ControllerDisconnected, true);
    trouble(&mut app, Trouble::ControllerDisconnected, true);
    let lost: Vec<&str> = app
        .toasts
        .iter()
        .map(|toast| toast.text.as_str())
        .filter(|text| *text == "Controller disconnected.")
        .collect();
    assert_eq!(lost.len(), 1, "one notice, not one per event");
    trouble(&mut app, Trouble::ConnectionLost, true);
    trouble(&mut app, Trouble::ReconnectGaveUp, true);
    assert_eq!(alert(&app), Some(Alert::Unreachable));
    app.update(Message::Event(Event::GuestEnded(Some(GuestEnd::from(
        SessionError::Removed,
    )))));
    assert!(
        app.dialog.is_none(),
        "after giving up, the pill stays the message"
    );
    assert_eq!(alert(&app), Some(Alert::Unreachable));
}

#[test]
fn no_video_waits_for_the_cue_like_a_stall() {
    let mut app = watching();
    let start = app.now;
    trouble(&mut app, Trouble::NoVideo, true);
    assert_eq!(alert(&app), None);
    app.now = start + STALL_CUE;
    app.update(Message::Tick);
    assert_eq!(alert(&app), Some(Alert::NoVideo));
    trouble(&mut app, Trouble::NoVideo, false);
    assert_eq!(alert(&app), None);
}

#[test]
fn the_release_shortcut_presses_the_button_of_the_pill() {
    let mut app = watching();
    assert!(app.update(Message::Guest(Msg::PressAlert)).is_empty());
    trouble(&mut app, Trouble::ConnectionLost, true);
    assert!(
        app.update(Message::Guest(Msg::PressAlert)).is_empty(),
        "no button, nothing to press"
    );
    trouble(&mut app, Trouble::ConnectionLost, false);
    trouble(
        &mut app,
        Trouble::AudioDeviceLost {
            output: true,
            fell_back: true,
        },
        true,
    );
    assert_eq!(
        app.update(Message::Guest(Msg::PressAlert)),
        [Effect::LoadAudioDevices]
    );
    assert!(app.guest.as_ref().is_some_and(|state| state.device_menu));
    trouble(&mut app, Trouble::ReconnectGaveUp, true);
    let effects = app.update(Message::Guest(Msg::PressAlert));
    assert!(
        effects.contains(&Effect::Join("K7Q2MZ".into())),
        "{effects:?}"
    );
}
