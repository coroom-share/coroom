#![allow(missing_docs)]

use coroom_desktop::l10n::format;
use coroom_desktop::remote::{RoomError, chat_text, session_text};
use coroom_session::SessionError;
use coroom_session::capture::CaptureError;
use coroom_session::codec::Codec;
use coroom_session::remote::ChatError;

const RAW: &str = "raw-detail-for-the-log";

fn path() -> (&'static str, String) {
    (
        "path",
        coroom_desktop::logging::log_path().display().to_string(),
    )
}

#[test]
fn each_room_error_shows_its_sentence_and_never_the_raw_text() {
    let cases = [
        (
            RoomError::Config(RAW.into()),
            "error-server-settings",
            false,
        ),
        (RoomError::Identity(RAW.into()), "error-identity", true),
        (
            RoomError::NoEncoder {
                codec: Some(Codec::Av1),
                backend: None,
            },
            "error-no-encoder",
            false,
        ),
        (
            RoomError::Capture(CaptureError::PermissionDenied),
            "error-capture-denied",
            false,
        ),
        (
            RoomError::Capture(CaptureError::TargetLost),
            "error-capture-lost",
            false,
        ),
        (
            RoomError::Capture(CaptureError::Unsupported(RAW.into())),
            "error-capture-unsupported",
            true,
        ),
        (
            RoomError::Capture(CaptureError::Backend(RAW.into())),
            "error-unknown",
            true,
        ),
        (RoomError::TestSource(RAW.into()), "error-unknown", true),
        (
            RoomError::Session(SessionError::Network(RAW.into())),
            "error-server-unreachable",
            false,
        ),
        (
            RoomError::Session(SessionError::Rejected(RAW.into())),
            "error-server-rejected",
            false,
        ),
        (
            RoomError::Session(SessionError::Media(RAW.into())),
            "error-media",
            true,
        ),
        (
            RoomError::Session(SessionError::Crypto(RAW.into())),
            "error-encryption",
            true,
        ),
        (
            RoomError::Session(SessionError::HostOnly),
            "error-unknown",
            true,
        ),
    ];
    for (error, id, with_path) in cases {
        let expected = if with_path {
            format(id, &[path()])
        } else {
            format(id, &[])
        };
        let shown = error.user_text();
        assert_eq!(shown, expected, "{error:?}");
        assert_ne!(shown, id, "{id} is missing from the catalog");
        assert!(
            !shown.contains(RAW),
            "{error:?} shows the raw text: {shown}"
        );
    }
}

#[test]
fn the_log_keeps_the_raw_text() {
    let error = RoomError::Session(SessionError::Network(RAW.into()));
    assert!(error.to_string().contains(RAW), "{error}");
    assert!(
        RoomError::Capture(CaptureError::PermissionDenied)
            .to_string()
            .starts_with("cannot capture the screen")
    );
}

#[test]
fn each_chat_error_has_its_own_sentence() {
    let cases = [
        (ChatError::Empty, "chat-error-empty"),
        (ChatError::ControlCharacters, "chat-error-control"),
        (ChatError::Opening, "chat-error-opening"),
        (ChatError::NoHost, "chat-error-no-host"),
        (ChatError::NoKeys, "chat-still-not-available"),
        (ChatError::Ended, "chat-error-ended"),
        (
            ChatError::ImageTooLarge { bytes: 3 << 20 },
            "chat-error-image-too-large",
        ),
        (ChatError::ImageInvalid, "chat-error-image-invalid"),
    ];
    for (error, id) in cases {
        let shown = chat_text(&error);
        assert_eq!(shown, format(id, &[]), "{error:?}");
        assert_ne!(shown, id, "{id} is missing from the catalog");
    }
    let failed = session_text(&SessionError::Chat(ChatError::Failed(RAW.into())));
    assert_eq!(failed, format("chat-error-failed", &[]));
    assert!(!failed.contains(RAW), "{failed}");
    let fast = chat_text(&ChatError::TooFast { wait_secs: 7 });
    assert!(
        fast.contains('7') && fast != "chat-error-too-fast",
        "{fast}"
    );
    let many = chat_text(&ChatError::TooManyImages { wait_secs: 41 });
    assert!(
        many.contains("41") && many != "chat-error-too-many-images",
        "{many}"
    );
    let long = chat_text(&ChatError::TooLong { chars: 2345 });
    assert!(long.contains("2000"), "{long}");
}
