use super::*;
use coroom_session::input::gamepad::PadNote;

#[test]
fn your_pad_says_what_you_send_or_why_it_does_not_reach_the_game() {
    use coroom_session::input::gamepad::{PadKind, PadLooks};
    let mut app = watching();
    let status = |app: &App| pad_status(app, app.guest.as_ref().expect("invitado"), app.now);
    let hint = |app: &App| pad_hint(app, app.guest.as_ref().expect("invitado"));
    let pads = |app: &mut App, pads: Vec<ConnectedPad>, link: PadLink| {
        app.update(Message::Guest(Msg::Pads(pads, link)));
    };
    let last_toast = |app: &App| app.toasts.last().map(|toast| toast.text.clone());
    pads(&mut app, Vec::new(), PadLink::default());
    assert_eq!(status(&app), None);
    assert_eq!(hint(&app), None);
    app.toasts.clear();
    let mut stats = shots::sample_stats();
    stats.allowed.gamepad_slot = Some(2);
    app.update(Message::Event(Event::GuestStats(Box::new(stats))));
    let none = status(&app).expect("estado");
    assert_eq!(none.problem, Some(PadProblem::NoPad));
    assert_eq!(none.tone, Tone::Warning);
    assert!(
        none.text.contains("player 2") && none.text.contains("doesn’t see any controller"),
        "{}",
        none.text
    );
    assert_eq!(last_toast(&app), Some(none.text.clone()));
    assert_eq!(hint(&app).as_deref(), Some("Player 2: no controller seen"));
    let keyboard = ConnectedPad {
        looks: PadLooks::NotAPad,
        ..shots::sample_pad(
            0x1234,
            0x0001,
            "Teclado de ejemplo",
            PadKind::Converted(PadNote::NoRawInterface),
            false,
        )
    };
    pads(&mut app, vec![keyboard], PadLink::default());
    let odd = status(&app).expect("estado");
    assert_eq!(odd.problem, Some(PadProblem::NotAPad));
    assert!(
        odd.text
            .contains("“Teclado de ejemplo” doesn’t look like a controller"),
        "{}",
        odd.text
    );
    assert_eq!(last_toast(&app), Some(odd.text));
    let pad = shots::sample_pad(0x1234, 0x5678, "Mando de ejemplo", PadKind::Hid, true);
    app.settings.input.pad = PadChoice::Pad(pad.key.clone());
    pads(&mut app, Vec::new(), PadLink::default());
    let missing = status(&app).expect("estado");
    assert_eq!(missing.problem, Some(PadProblem::ChosenMissing));
    assert!(
        missing
            .text
            .contains("“Mando de ejemplo”, the one you chose, is not connected")
    );
    app.toasts.clear();
    pads(&mut app, vec![pad.clone()], PadLink::default());
    let waiting = status(&app).expect("estado");
    assert_eq!(waiting.problem, None);
    assert!(waiting.text.contains("waiting for"), "{}", waiting.text);
    assert_eq!(hint(&app), None);
    app.now += PAD_ANSWER_WAIT;
    assert_eq!(
        status(&app).and_then(|status| status.problem),
        Some(PadProblem::NoAnswer)
    );
    let ready = |raw: bool, note: Option<PadNote>| PadLink {
        raw: Some(raw),
        report: Some(PadReport {
            state: HostPadState::Ready,
            note,
        }),
        error: None,
        pressed: Default::default(),
    };
    pads(&mut app, vec![pad.clone()], ready(true, None));
    let sent = status(&app).expect("estado");
    assert_eq!(sent.problem, None);
    assert_eq!(
        sent.text,
        "You are sending “Mando de ejemplo” as player 2, as is."
    );
    assert_eq!(hint(&app), None);
    pads(
        &mut app,
        vec![pad.clone()],
        ready(false, Some(PadNote::NotAGamepad)),
    );
    assert_eq!(
        status(&app).map(|status| status.text).as_deref(),
        Some(
            "You are sending “Mando de ejemplo” as player 2, converted to Xbox 360: it doesn’t \
             describe itself as a controller."
        )
    );
    app.toasts.clear();
    let failed = PadLink {
        raw: Some(false),
        report: Some(PadReport {
            state: HostPadState::Failed("cannot open /dev/uinput".to_owned()),
            note: None,
        }),
        error: None,
        pressed: Default::default(),
    };
    pads(&mut app, vec![pad.clone()], failed.clone());
    let broken = status(&app).expect("estado");
    assert_eq!(broken.problem, Some(PadProblem::HostFailed));
    assert_eq!(broken.tone, Tone::Error);
    assert!(
        broken.text.contains("isn’t reaching the game")
            && !broken.text.contains("/dev/uinput")
            && broken.text.contains("has to fix it"),
        "{}",
        broken.text
    );
    assert_eq!(last_toast(&app), Some(broken.text.clone()));
    assert_eq!(
        hint(&app).as_deref(),
        Some("Your controller isn’t arriving: failure on the host’s computer")
    );
    app.toasts.clear();
    pads(&mut app, vec![pad.clone()], failed);
    assert_eq!(last_toast(&app), None);
    pads(
        &mut app,
        vec![pad.clone()],
        PadLink {
            raw: Some(false),
            report: Some(PadReport {
                state: HostPadState::Paused,
                note: None,
            }),
            error: None,
            pressed: Default::default(),
        },
    );
    assert_eq!(
        status(&app).and_then(|status| status.problem),
        Some(PadProblem::HostPaused)
    );
    pads(
        &mut app,
        Vec::new(),
        PadLink {
            error: Some("sin acceso a /dev/input".to_owned()),
            ..PadLink::default()
        },
    );
    let unreadable = status(&app).expect("estado");
    assert_eq!(unreadable.problem, Some(PadProblem::Unreadable));
    assert!(!unreadable.text.contains("sin acceso a /dev/input"));
    assert!(unreadable.text.contains("in the log"));
}
