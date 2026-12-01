use super::*;

#[test]
fn no_decoder_and_an_unreadable_controller_fail_their_rows() {
    let checks = guest_checks(
        &[],
        &GuestFacts {
            unreadable_controllers: 1,
        },
    );
    assert_eq!(
        checks,
        [
            (
                Check::VideoDecoder,
                CheckState::Failed(Failure::NoVideoDecoder)
            ),
            (
                Check::ControllersReadable,
                CheckState::Failed(Failure::ControllersUnreadable)
            ),
        ]
    );
    assert_eq!(
        rows(&checks),
        json!([
            {"check": "video_decoder", "failure": {"id": "error_no_decoder"}},
            {"check": "controllers_readable", "failure": {"id": "readiness_controller_unreadable"}},
        ])
    );
}

#[test]
fn readable_controllers_are_ready() {
    let checks = guest_checks(&[], &GuestFacts::default());
    assert_eq!(checks[1], (Check::ControllersReadable, CheckState::Ready));
    assert_eq!(rows(&checks)[1]["failure"], Value::Null);
}
