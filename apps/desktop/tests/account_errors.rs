#![allow(missing_docs)]

use coroom_desktop::account::{AccountError, account_text};
use coroom_desktop::l10n::format;

const RAW: &str = "raw-detail-for-the-log";

#[test]
fn each_account_error_shows_its_sentence_and_never_the_raw_text() {
    let path = (
        "path",
        coroom_desktop::logging::log_path().display().to_string(),
    );
    let cases = [
        (
            AccountError::Unreachable(RAW.into()),
            "error-server-unreachable",
            false,
        ),
        (
            AccountError::Certificate(RAW.into()),
            "error-certificate",
            true,
        ),
        (
            AccountError::InvalidAddress(RAW.into()),
            "error-address",
            false,
        ),
        (AccountError::Credentials, "error-credentials", false),
        (
            AccountError::TooManyAttempts,
            "error-too-many-attempts",
            false,
        ),
        (AccountError::NameTaken, "error-name-taken", false),
        (AccountError::Invitation, "error-invitation", false),
        (
            AccountError::Server(RAW.into()),
            "error-server-failed",
            true,
        ),
        (AccountError::Local(RAW.into()), "error-saved-account", true),
    ];
    for (error, id, with_path) in cases {
        let expected = if with_path {
            format(id, std::slice::from_ref(&path))
        } else {
            format(id, &[])
        };
        let shown = account_text(&error);
        assert_eq!(shown, expected, "{error:?}");
        assert_ne!(shown, id, "{id} is missing from the catalog");
        assert!(
            !shown.contains(RAW),
            "{error:?} shows the raw text: {shown}"
        );
    }
}
