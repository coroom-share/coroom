#![allow(missing_docs)]

use coroom_desktop::l10n;

const REASONS: &[&str] = &[
    "home-offline-reason",
    "home-hosting-reason",
    "home-visiting-reason",
    "home-code-reason",
    "host-pause-reason",
    "host-source-busy-reason",
];

#[test]
fn the_reason_beside_a_disabled_control_has_at_most_eight_words() {
    for language in ["en", "es"] {
        let bundle = l10n::bundle(language).expect("bundle");
        let values = [("length", "6".to_owned())];
        for id in REASONS {
            let text = l10n::render_with(&bundle, id, Some(&l10n::args(&values)))
                .unwrap_or_else(|| panic!("{language}: {id} does not render"));
            let words = text.split_whitespace().count();
            assert!(words <= 8, "{language} {id} ({words}): {text}");
        }
    }
}
