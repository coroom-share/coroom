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
fn accepting_a_new_identity_pins_it_and_joins_again() {
    let mut app = joined(JoinFailure::IdentityChanged);
    let effects = app.update(Message::Home(Msg::AcceptIdentity));
    assert!(matches!(effects.as_slice(), [Effect::ReadIdentity { .. }]));
    let effects = app.update(Message::Event(Event::IdentityRead(Ok("ab".repeat(32)))));
    let server = &app.account.as_ref().expect("account").server;
    assert_eq!(
        server.fingerprint.as_deref(),
        Some("ab".repeat(32).as_str())
    );
    assert_eq!(app.settings.servers.first(), Some(server));
    assert!(effects.contains(&Effect::SaveSettings));
    assert!(effects.contains(&Effect::Join("W3RN7P".to_owned())));
}

#[test]
fn cancel_or_an_unreadable_identity_keep_the_code() {
    let mut app = joined(JoinFailure::IdentityChanged);
    app.update(Message::Home(Msg::CancelIdentity));
    assert_eq!(app.home.join_failure, None);
    assert_eq!(app.home.code, "W3RN7P");
    let mut app = joined(JoinFailure::IdentityChanged);
    app.update(Message::Event(Event::IdentityRead(Err("down".to_owned()))));
    assert_eq!(app.home.join_failure, Some(JoinFailure::ServerSilent));
}
