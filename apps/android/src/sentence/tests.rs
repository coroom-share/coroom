use coroom_session::SessionError;
use coroom_session::account::{AccountError, FriendChange, FriendError};
use coroom_session::audio::AudioError;
use coroom_session::codec::picture::PictureError;
use coroom_session::input::gamepad::PadNote;
use coroom_session::remote::audio::AudioIssue;
use coroom_session::remote::{ChatError, JoinFailure, RelayProblem, SessionWarning};
use coroom_session::update::UpdateError;

use super::*;

mod resources;
mod samples;

#[test]
fn every_account_error_has_its_own_sentence() {
    let ids: Vec<_> = samples::accounts()
        .iter()
        .map(|err| account(err).id)
        .collect();
    assert_eq!(
        ids,
        [
            "error_server_unreachable",
            "error_certificate",
            "error_address",
            "error_credentials",
            "error_too_many_attempts",
            "error_name_taken",
            "error_invitation",
            "error_server_failed",
            "error_saved_account",
        ]
    );
    assert_eq!(
        friend(&FriendError::Account(AccountError::NameTaken)).id,
        "error_name_taken"
    );
}

#[test]
fn friend_changes_carry_the_name_as_an_argument() {
    let befriended = friend_change(&FriendChange::Befriended("Ana".to_owned()));
    assert_eq!(befriended.id, "friend_befriended");
    assert_eq!(befriended.args, [Arg::Text("Ana".to_owned())]);
    assert_eq!(friend_change(&FriendChange::Removed).id, "friend_removed");
}

#[test]
fn failures_send_the_sentence_and_keep_the_detail_for_the_log() {
    let failure = Failure::from(AccountError::Server("db_down: disk full".to_owned()));
    let json = serde_json::to_string(&failure.sentence).expect("json");
    assert!(!json.contains("disk full"), "{json}");
    assert!(failure.detail.contains("disk full"));
    assert_eq!(
        serde_json::to_value(&failure.sentence).expect("json"),
        serde_json::json!({"id": "error_server_failed"})
    );
    assert_eq!(
        Failure::from("bad args".to_owned()).sentence.id,
        "error_unknown"
    );
}

#[test]
fn session_errors_follow_their_kind() {
    assert_eq!(
        session(&SessionError::Network("reset".to_owned())).id,
        "error_server_unreachable"
    );
    assert_eq!(session(&SessionError::Removed).id, "error_unknown");
    assert_eq!(
        session(&SessionError::Join(JoinFailure::NoRoom)).id,
        "join_no_room"
    );
    assert_eq!(
        session(&SessionError::Join(JoinFailure::IdentityChanged)).id,
        "join_identity_changed"
    );
    assert_eq!(
        session(&SessionError::Chat(ChatError::TooFast { wait_secs: 3 })),
        Sentence::new("chat_error_too_fast").with(3)
    );
}

#[test]
fn audio_and_relay_problems_keep_their_reason_for_the_log() {
    let issue = audio(&AudioIssue::MicLost(AudioError::NoSuchDevice(
        "USB".to_owned(),
    )));
    assert_eq!(issue, Sentence::new("audio_microphone_stopped"));
    assert_eq!(
        relay(&RelayProblem::Disabled),
        Sentence::new("error_relay_disabled")
    );
}

#[test]
fn unnamed_guests_are_a_guest_and_unknown_pad_notes_say_nothing() {
    let warned = warning(&SessionWarning::SameIdentity { who: String::new() });
    assert_eq!(
        warned.args,
        [Arg::Sentence(Sentence::new("warning_a_guest"))]
    );
    let named = warning(&SessionWarning::SameIdentity {
        who: "Bea".to_owned(),
    });
    assert_eq!(named.args, [Arg::Text("Bea".to_owned())]);
    assert_eq!(pad_note(PadNote::Unknown), None);
    assert_eq!(
        pad_note(PadNote::HeldElsewhere).map(|note| note.id),
        Some("pad_note_held_elsewhere")
    );
}

#[test]
fn an_animation_that_is_too_large_says_so() {
    assert_eq!(
        picture(&PictureError::TooLarge, true).id,
        "image_animation_too_large"
    );
    assert_eq!(
        picture(&PictureError::TooLarge, false).id,
        "chat_error_image_too_large"
    );
    assert_eq!(picture(&PictureError::Corrupt, true).id, "image_unreadable");
}

#[test]
fn update_errors_never_show_their_detail() {
    let damaged = update_text(&UpdateError::Damaged("sha mismatch".to_owned()));
    assert_eq!(damaged, Sentence::new("error_update_damaged"));
    assert_eq!(
        update_text(&UpdateError::Other("x".to_owned())).id,
        "error_unknown"
    );
}
