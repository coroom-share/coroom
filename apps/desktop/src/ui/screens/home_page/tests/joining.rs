use coroom_session::remote::JoinFailure;

use super::*;
use crate::ui::screens::home::joining as flow;
use crate::ui::shots::signed_in;

fn joined(failure: JoinFailure) -> App {
    let mut app = app();
    signed_in(&mut app, Page::Home);
    app.update(Message::Home(Msg::Code("w3r n7p".to_owned())));
    let effects = app.update(Message::Home(Msg::Join));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Join(_)))
    );
    assert_eq!(app.screen, Screen::Guest);
    app.update(Message::Event(Event::JoinFailed(failure)));
    app
}

#[test]
fn a_refused_join_comes_back_home_with_the_code_and_one_line() {
    let app = joined(JoinFailure::Full);
    assert_eq!(app.screen, Screen::Main);
    assert_eq!(app.page, Page::Home);
    assert_eq!(app.home.code, "W3RN7P");
    assert_eq!(flow::grouped(&app.home.code), "W3R N7P");
    assert_eq!(app.home.join_failure, Some(JoinFailure::Full));
    assert!(app.dialog.is_none(), "no dialog");
    for failure in [
        JoinFailure::NoRoom,
        JoinFailure::Full,
        JoinFailure::ServerSilent,
        JoinFailure::IdentityChanged,
    ] {
        assert!(flow::sentence(failure).split_whitespace().count() <= 8);
    }
}

#[test]
fn typing_clears_the_failure_and_codes_group_in_threes() {
    let mut app = joined(JoinFailure::NoRoom);
    app.update(Message::Home(Msg::Code("W3R N7".to_owned())));
    assert_eq!(app.home.join_failure, None);
    assert_eq!(flow::grouped("W3"), "W3");
    assert_eq!(flow::grouped("W3R"), "W3R");
    assert_eq!(flow::grouped("W3RN"), "W3R N");
}

#[test]
fn a_changed_identity_shows_only_its_sentence() {
    let app = joined(JoinFailure::IdentityChanged);
    assert_eq!(app.home.join_failure, Some(JoinFailure::IdentityChanged));
    assert_eq!(app.home.code, "W3RN7P");
    assert_eq!(
        flow::sentence(JoinFailure::IdentityChanged),
        t!("readiness-join-identity")
    );
}

#[test]
fn the_advisory_line_stays_beside_the_reason_join_is_disabled() {
    use coroom_session::readiness::{Check, CheckState, Failure, Readiness};
    let mut app = app();
    signed_in(&mut app, Page::Home);
    let failed = CheckState::Failed(Failure::NoVideoDecoder);
    app.update(Message::Readiness(crate::ui::readiness::Msg::Results(
        Readiness {
            states: vec![(Check::VideoDecoder, failed)],
        },
    )));
    assert!(
        view::join_reason(&app).is_some(),
        "an empty code disables Join"
    );
    assert!(
        view::join_advisory(&app),
        "the failed Join check still shows"
    );
    app.home.join_failure = Some(JoinFailure::NoRoom);
    assert!(!view::join_advisory(&app), "a join error takes the line");
}
