#![allow(missing_docs)]

use coroom_desktop::l10n::format;
use coroom_desktop::update::{UpdateError, install_text, update_text};

const RAW: &str = "raw-detail-for-the-log";

#[test]
fn each_update_failure_shows_its_sentence_and_never_the_raw_text() {
    let path = (
        "path",
        coroom_desktop::logging::log_path().display().to_string(),
    );
    let cases = [
        (
            UpdateError::Network(RAW.into()),
            format("error-update-network", &[]),
        ),
        (
            UpdateError::Damaged(RAW.into()),
            format("error-update-damaged", &[]),
        ),
        (
            UpdateError::Disk(RAW.into()),
            format("error-update-disk", &[]),
        ),
        (
            UpdateError::Install(RAW.into()),
            format("error-update-install", std::slice::from_ref(&path)),
        ),
        (
            UpdateError::Other(RAW.into()),
            format("error-unknown", std::slice::from_ref(&path)),
        ),
    ];
    for (error, expected) in cases {
        let shown = update_text(&error);
        assert_eq!(shown, expected, "{error:?}");
        assert!(
            !shown.starts_with("error-"),
            "missing from the catalog: {shown}"
        );
        assert!(
            !shown.contains(RAW),
            "{error:?} shows the raw text: {shown}"
        );
        assert_eq!(error.to_string(), RAW, "the log keeps the detail");
    }
    assert_eq!(install_text(), format("error-update-install", &[path]));
}
