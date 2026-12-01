use coroom_desktop::remote::warning_text;
use coroom_session::remote::SessionWarning;

fn all() -> Vec<(SessionWarning, bool)> {
    let who = || "Bea".to_owned();
    vec![
        (SessionWarning::NoVoice, true),
        (SessionWarning::NoVoiceProcessing, true),
        (SessionWarning::NoGameAudio, true),
        (SessionWarning::GameAudioMixed, false),
        (SessionWarning::GameAudioStopped, true),
        (SessionWarning::AudioFailed, true),
        (SessionWarning::InputDenied, false),
        (SessionWarning::InputFailed, true),
        (
            SessionWarning::PadNotCreated {
                who: who(),
                slot: 2,
            },
            false,
        ),
        (SessionWarning::GuestInputDisabled { who: who() }, false),
        (SessionWarning::HostKeyUnverified, false),
        (SessionWarning::InputKeyFailed, true),
        (SessionWarning::Encryption, true),
        (SessionWarning::ChatSendFailed, true),
        (SessionWarning::ChatClearFailed, true),
        (SessionWarning::SameIdentity { who: who() }, false),
        (SessionWarning::GuestJoinFailed { who: who() }, true),
        (
            SessionWarning::GuestUnreachable {
                who: who(),
                relay: false,
            },
            false,
        ),
        (
            SessionWarning::GuestUnreachable {
                who: who(),
                relay: true,
            },
            false,
        ),
        (SessionWarning::GuestConnectFailed { who: who() }, true),
        (
            SessionWarning::GuestVideoLimit {
                who: who(),
                width: 1920,
                height: 1080,
                fps: 60,
            },
            false,
        ),
        (SessionWarning::NoCommonCodec, false),
        (SessionWarning::VideoFormatReduced, false),
        (
            SessionWarning::EncoderFailed {
                codec: "AV1".into(),
            },
            true,
        ),
        (SessionWarning::CaptureStalled { secs: 5 }, false),
        (SessionWarning::ServerNotice, true),
        (SessionWarning::HandoffReplyFailed, true),
        (SessionWarning::Internal, true),
    ]
}

#[test]
fn each_warning_has_its_own_sentence_and_failures_name_the_log() {
    let log = coroom_desktop::logging::log_path().display().to_string();
    let mut texts = Vec::new();
    for (warning, names_log) in all() {
        let text = warning_text(&warning);
        assert!(!text.is_empty(), "{warning:?}");
        assert_eq!(text.contains(&log), names_log, "{warning:?}: {text}");
        assert!(!texts.contains(&text), "{warning:?}: {text}");
        texts.push(text);
    }
}

#[test]
fn warnings_name_the_guest_and_their_numbers() {
    let pad = warning_text(&SessionWarning::PadNotCreated {
        who: "Bea".into(),
        slot: 2,
    });
    assert!(pad.contains("Bea") && pad.contains("player 2"), "{pad}");
    let limit = warning_text(&SessionWarning::GuestVideoLimit {
        who: "Bea".into(),
        width: 1920,
        height: 1080,
        fps: 60,
    });
    assert!(
        limit.contains("1920×1080") && limit.contains("60"),
        "{limit}"
    );
    let nameless = warning_text(&SessionWarning::GuestJoinFailed { who: String::new() });
    assert!(nameless.starts_with("A guest"), "{nameless}");
}
