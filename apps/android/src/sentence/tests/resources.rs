use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::*;

fn main_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packaging/android/app/src/main")
}

fn strings(folder: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let dir = main_dir().join("res").join(folder);
    for entry in std::fs::read_dir(&dir).expect("res folder") {
        let path = entry.expect("entry").path();
        let xml = std::fs::read_to_string(&path).expect("strings file");
        for part in xml.split("<string name=\"").skip(1) {
            let (name, rest) = part.split_once('"').expect("name");
            let body = rest.split_once('>').expect("open").1;
            let text = body.split_once("</string>").expect("close").0;
            found.insert(name.to_owned(), text.to_owned());
        }
    }
    found
}

fn placeholders(text: &str) -> usize {
    (1..=9)
        .take_while(|n| text.contains(&format!("%{n}$")))
        .count()
}

fn walk(sentence: &Sentence, seen: &mut BTreeMap<&'static str, usize>) {
    let before = seen.insert(sentence.id, sentence.args.len());
    assert!(
        before.is_none_or(|count| count == sentence.args.len()),
        "{} is sent with different argument counts",
        sentence.id
    );
    for arg in &sentence.args {
        if let Arg::Sentence(inner) = arg {
            walk(inner, seen);
        }
    }
}

#[test]
fn every_sentence_exists_in_english_and_spanish_with_its_arguments() {
    let mut seen = BTreeMap::new();
    for sentence in samples::every() {
        walk(&sentence, &mut seen);
    }
    let english = strings("values");
    let spanish = strings("values-es");
    for (id, count) in &seen {
        for (lang, catalog) in [("en", &english), ("es", &spanish)] {
            let text = catalog
                .get(*id)
                .unwrap_or_else(|| panic!("{id} is missing in {lang}"));
            assert_eq!(placeholders(text), *count, "{lang} {id}: {text}");
        }
    }
}

#[test]
fn the_interface_resolves_every_sentence_it_can_receive() {
    let mut seen = BTreeMap::new();
    for sentence in samples::every() {
        walk(&sentence, &mut seen);
    }
    let table =
        std::fs::read_to_string(main_dir().join("kotlin/coroom/android/bridge/SentenceIds.kt"))
            .expect("sentence table");
    let missing: BTreeSet<_> = seen
        .keys()
        .filter(|id| !table.contains(&format!("\"{id}\" to R.string.{id},")))
        .collect();
    assert!(missing.is_empty(), "not in SentenceIds.kt: {missing:?}");
}

fn longest_sentence(text: &str) -> usize {
    text.split(['.', ';', ':', '?', '!'])
        .map(|part| part.split_whitespace().count())
        .max()
        .unwrap_or(0)
}

#[test]
fn every_sentence_it_can_send_has_at_most_eight_words() {
    let mut seen = BTreeMap::new();
    for sentence in samples::every() {
        walk(&sentence, &mut seen);
    }
    for (lang, catalog) in [("en", strings("values")), ("es", strings("values-es"))] {
        for id in seen.keys() {
            let text = &catalog[*id];
            assert!(longest_sentence(text) <= 8, "{lang} {id}: {text}");
        }
    }
}
