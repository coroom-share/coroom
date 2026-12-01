#![allow(missing_docs)]

use std::collections::{BTreeMap, BTreeSet};

use coroom_desktop::l10n;

const MAX_WORDS: usize = 8;

const PREFIXES: &[&str] = &[
    "error-",
    "warning-",
    "notice-",
    "readiness-failed-",
    "readiness-join-",
];

const PARTS: &[&str] = &[
    "error",
    "errors",
    "fail",
    "failed",
    "failure",
    "unreadable",
    "denied",
    "refused",
    "lost",
    "stopped",
    "unreachable",
    "offline",
    "stalled",
    "cannot",
    "rejected",
    "invalid",
    "expired",
];

const PIECES: &[&str] = &[
    "could-not",
    "not-opened",
    "not-created",
    "without-connection",
    "controllers-reason-",
    "controller-failure",
    "controller-without-create",
    "update-folder-text",
    "update-msix",
    "update-app-old-text",
    "update-server-old-text",
];

const LOG_ONLY: &[&str] = &[
    "portal-",
    "runner-error-loop-window",
    "runner-could-not-open-window",
    "runner-could-not-create-surface",
    "runner-could-not-prepare-gpu",
    "runner-could-not-prepare-window",
    "settings-could-not-save-settings",
    "settings-could-not-prepare-settings",
    "settings-could-not-create-err",
];

const EMBEDDED: &[&str] = &["path", "err", "error", "reason", "why", "problem", "detail"];

fn is_failure(id: &str) -> bool {
    if LOG_ONLY.iter().any(|prefix| id.starts_with(prefix)) {
        return false;
    }
    PREFIXES.iter().any(|prefix| id.starts_with(prefix))
        || id.split('-').any(|part| PARTS.contains(&part))
        || PIECES.iter().any(|piece| id.contains(piece))
}

fn failures(language: &str) -> BTreeMap<String, BTreeSet<String>> {
    l10n::sources(language)
        .iter()
        .flat_map(|source| l10n::messages(source))
        .filter(|(id, _)| is_failure(id))
        .collect()
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

#[test]
fn every_failure_message_has_at_most_eight_words() {
    let mut long = Vec::new();
    for language in ["en", "es"] {
        let bundle = l10n::bundle(language).expect("bundle");
        let catalog = failures(language);
        assert!(catalog.len() > 120, "{language}: {}", catalog.len());
        for (id, variables) in catalog {
            let values: Vec<(&str, String)> = variables
                .iter()
                .map(|name| (name.as_str(), "X".to_owned()))
                .collect();
            let text = l10n::render_with(&bundle, &id, Some(&l10n::args(&values)))
                .unwrap_or_else(|| panic!("{language}: {id} does not render"));
            if words(&text) > MAX_WORDS {
                long.push(format!("{language} {id} ({}): {text}", words(&text)));
            }
        }
    }
    assert!(
        long.is_empty(),
        "longer than {MAX_WORDS} words:\n{}",
        long.join("\n")
    );
}

#[test]
fn no_failure_message_embeds_a_path_or_another_error() {
    let mut embedded = Vec::new();
    for language in ["en", "es"] {
        for (id, variables) in failures(language) {
            let found: Vec<&String> = variables
                .iter()
                .filter(|name| EMBEDDED.contains(&name.as_str()))
                .collect();
            if !found.is_empty() {
                embedded.push(format!("{language} {id}: {found:?}"));
            }
        }
    }
    assert!(embedded.is_empty(), "embedded:\n{}", embedded.join("\n"));
}

#[test]
fn the_word_rule_catches_a_long_sentence() {
    assert!(is_failure("error-server-unreachable"));
    assert!(is_failure("settings-could-not-use-output"));
    assert!(!is_failure("settings-font-installed"));
    assert!(!is_failure("portal-could-not-save-permission"));
    assert!(is_failure("notice-no-video"));
    assert!(is_failure("readiness-join-full"));
    assert!(!is_failure("room-notice-immersive-keys"));
    assert_eq!(words("The server isn’t answering."), 4);
    assert!(words("one two three four five six seven eight nine") > MAX_WORDS);
}
