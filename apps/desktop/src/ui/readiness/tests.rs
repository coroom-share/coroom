use std::time::Duration;

use coroom_session::readiness::{Check, CheckState, Failure, Fix, RemoteControlError, Side};

use super::*;
use crate::ui::app::tests::app;
use crate::ui::app::{Effect, Message, Page};

fn results(app: &mut App, states: Vec<(Check, CheckState)>) {
    app.update(Message::Readiness(Msg::Results(Readiness { states })));
}

#[test]
fn check_again_runs_every_check_off_the_page_and_results_land_on_the_rows() {
    let mut app = app();
    assert_eq!(
        app.readiness.status(Check::VideoEncoder),
        CheckState::Checking
    );
    let effects = app.update(Message::Readiness(Msg::CheckAgain));
    let [Effect::CheckReadiness { checks, pads, .. }] = effects.as_slice() else {
        unreachable!("{effects:?}")
    };
    assert_eq!(checks.len(), Check::HOST.len() + Check::GUEST.len());
    assert!(*pads, "outside a room the controllers are sampled");
    let again = app.update(Message::Readiness(Msg::CheckAgain));
    assert!(again.is_empty(), "one run at a time");
    let failed = CheckState::Failed(Failure::NoVideoEncoder);
    results(&mut app, vec![(Check::VideoEncoder, failed.clone())]);
    assert_eq!(app.readiness.status(Check::VideoEncoder), failed);
    assert!(app.readiness.pending(Side::Host));
    assert!(!app.readiness.pending(Side::Guest));
}

#[test]
fn allow_saves_the_remote_control_token_and_checks_again() {
    let mut app = app();
    let effects = app.update(Message::Readiness(Msg::Act(Fix::Allow)));
    assert!(matches!(effects.as_slice(), [Effect::AllowRemoteControl]));
    let effects = app.update(Message::Readiness(Msg::Allowed(Ok(Some("token".into())))));
    assert_eq!(app.host.restore_tokens.input(), Some("token"));
    assert!(matches!(
        effects.as_slice(),
        [
            Effect::SaveRestoreTokens(_),
            Effect::CheckReadiness { saved: true, .. }
        ]
    ));
}

#[test]
fn a_refused_permission_stays_red_without_an_action() {
    let mut app = app();
    app.update(Message::Readiness(Msg::Allowed(Err(
        RemoteControlError::Refused,
    ))));
    let state = app.readiness.status(Check::RemoteControl);
    assert_eq!(state, CheckState::Failed(Failure::RemoteControlRefused));
    assert!(Failure::RemoteControlRefused.fix().is_none());
    assert!(app.host.restore_tokens.input().is_none());
}

#[test]
fn copy_report_says_copied_for_a_moment() {
    let mut app = app();
    let effects = app.update(Message::Readiness(Msg::CopyReport));
    assert!(matches!(effects.as_slice(), [Effect::Copy(_)]));
    assert!(app.readiness.copied(app.now));
    assert!(
        !app.readiness
            .copied(app.now + COPIED_FOR + Duration::from_millis(1))
    );
}

#[test]
fn open_diagnostics_marks_the_first_failing_row_until_it_is_ready() {
    let mut app = app();
    crate::ui::shots::signed_in(&mut app, Page::Home);
    let failed = |failure| CheckState::Failed(failure);
    results(
        &mut app,
        vec![
            (
                Check::ControllersReadable,
                failed(Failure::ControllersUnreadable),
            ),
            (Check::VideoDecoder, failed(Failure::NoVideoDecoder)),
        ],
    );
    app.update(Message::Readiness(Msg::Open(Side::Guest)));
    assert_eq!(app.page, Page::Settings);
    assert_eq!(app.settings_page.page, SettingsPage::Help);
    assert_eq!(app.readiness.marked, Some(Check::ControllersReadable));
    results(
        &mut app,
        vec![(Check::ControllersReadable, CheckState::Ready)],
    );
    assert_eq!(app.readiness.marked, None);
    assert!(app.readiness.pending(Side::Guest));
    let effects = app.update(Message::Readiness(Msg::OpenLogFolder));
    assert!(matches!(effects.as_slice(), [Effect::OpenFolder(_)]));
}

#[test]
fn every_failure_fits_in_eight_words() {
    let name = || "Sample".to_owned();
    for failure in [
        Failure::RemoteControlNotAllowed,
        Failure::RemoteControlRefused,
        Failure::RemoteControlUnavailable,
        Failure::NoScreenCapture,
        Failure::NoVideoEncoder,
        Failure::NoVirtualControllers,
        Failure::AudioUnavailable,
        Failure::AudioDeviceMissing {
            output: true,
            name: name(),
        },
        Failure::AudioDeviceMissing {
            output: false,
            name: name(),
        },
        Failure::NoController,
        Failure::ChosenControllerMissing { name: name() },
        Failure::ControllersUnreadable,
        Failure::NoVideoDecoder,
    ] {
        let words = failure_text(&failure).split_whitespace().count();
        assert!(words <= 8, "{failure:?}: {words} words");
    }
}
