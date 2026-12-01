use std::time::Duration;

use super::*;
use crate::ui::app::tests::app;
use crate::ui::app::{Effect, Message, Page};

#[test]
fn a_check_is_running_until_its_result_arrives_and_check_again_resets_it() {
    let mut app = app();
    assert_eq!(app.readiness.status(Check::Encoder), Status::Running);
    app.update(Message::Readiness(Msg::Results(vec![(
        Check::Encoder,
        Status::Failed(Failure::Encoder),
    )])));
    assert_eq!(
        app.readiness.status(Check::Encoder),
        Status::Failed(Failure::Encoder)
    );
    assert_eq!(
        app.readiness.first_failure(Section::Share),
        Some(Check::Encoder)
    );
    assert_eq!(app.readiness.first_failure(Section::Join), None);
    app.update(Message::Readiness(Msg::CheckAgain));
    assert_eq!(app.readiness.status(Check::Encoder), Status::Running);
}

#[test]
fn only_coroom_actions_are_offered() {
    assert_eq!(Failure::NotAllowed.action(), Some(Action::Allow));
    assert_eq!(Failure::Headphones.action(), Some(Action::ChooseAudio));
    assert_eq!(Failure::VirtualPads.action(), None);
    assert_eq!(Failure::Decoder.action(), None);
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
fn diagnostics_open_on_the_help_page() {
    let mut app = app();
    crate::ui::shots::signed_in(&mut app, Page::Home);
    app.update(Message::Readiness(Msg::Open(Section::Share)));
    assert_eq!(app.page, Page::Settings);
    assert_eq!(app.settings_page.page, SettingsPage::Help);
    let effects = app.update(Message::Readiness(Msg::OpenLogFolder));
    assert!(matches!(effects.as_slice(), [Effect::OpenFolder(_)]));
}

#[test]
fn every_failure_fits_in_eight_words() {
    for failure in [
        Failure::NotAllowed,
        Failure::Capture,
        Failure::Encoder,
        Failure::VirtualPads,
        Failure::Headphones,
        Failure::Microphone,
        Failure::NoController,
        Failure::PadsUnreadable,
        Failure::Decoder,
    ] {
        let words = view::failure_text(failure).split_whitespace().count();
        assert!(words <= 8, "{failure:?}: {words} words");
    }
}

#[test]
fn open_diagnostics_marks_the_first_failing_row_until_it_is_ready() {
    let mut app = app();
    crate::ui::shots::signed_in(&mut app, Page::Home);
    assert!(!app.readiness.pending(Section::Join));
    let failed = |failure| Status::Failed(failure);
    app.update(Message::Readiness(Msg::Results(vec![
        (Check::PadsRead, failed(Failure::PadsUnreadable)),
        (Check::Decoder, failed(Failure::Decoder)),
    ])));
    assert!(app.readiness.pending(Section::Join));
    assert!(!app.readiness.pending(Section::Share));
    app.update(Message::Readiness(Msg::Open(Section::Join)));
    assert_eq!(app.readiness.marked, Some(Check::PadsRead));
    app.update(Message::Readiness(Msg::Results(vec![(
        Check::PadsRead,
        Status::Ready(None),
    )])));
    assert_eq!(app.readiness.marked, None);
    assert!(app.readiness.pending(Section::Join));
}
