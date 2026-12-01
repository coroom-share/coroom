use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::taps::pace;
use super::*;
use crate::platform::group::group;
use crate::platform::ring::{SILENCE_AFTER, Shared};
use crate::{AudioConfig, AudioError, AudioFormat, AudioSource, FRAME_DURATION};

mod clock;
mod filter_change;
mod pace;

#[test]
fn filters_match_keys_without_case() {
    let all = AppFilter::AllExcept(vec!["Chat".into()]);
    assert!(all.includes("game.exe"));
    assert!(!all.includes("chat"));
    let only = AppFilter::Only(vec!["game.exe".into()]);
    assert!(only.includes("GAME.EXE"));
    assert!(!only.includes("browser"));
}

#[test]
fn streams_group_by_app() {
    let apps = group([
        ("Browser".into(), "Browser".into(), "1".into()),
        ("browser".into(), "Browser".into(), "2".into()),
        ("Game".into(), "Game".into(), "3".into()),
        ("browser".into(), "Browser".into(), "2".into()),
        (String::new(), "no key".into(), "4".into()),
    ]);
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[0].key, "browser");
    assert_eq!(apps[0].streams, vec!["1".to_owned(), "2".to_owned()]);
    assert_eq!(apps[1].name, "Game");
}

#[derive(Default)]
struct Fake {
    opened: Mutex<HashMap<String, Arc<Shared>>>,
}

impl Fake {
    fn stream(&self, stream: &str) -> Arc<Shared> {
        let opened = self.opened.lock().unwrap();
        Arc::clone(opened.get(stream).expect("open stream"))
    }
}

impl AppBackend for Fake {
    fn playing(&self) -> Result<Vec<PlayingApp>, AudioError> {
        Ok(group([
            ("game".into(), "Game".into(), "a".into()),
            ("voice".into(), "Voice".into(), "b".into()),
        ]))
    }

    fn open(&self, stream: &str, format: AudioFormat) -> Result<Tap, AudioError> {
        let shared = Shared::new(format);
        self.opened
            .lock()
            .unwrap()
            .insert(stream.to_owned(), Arc::clone(&shared));
        Ok(Tap {
            shared,
            _guard: Box::new(()),
        })
    }

    fn label(&self) -> &'static str {
        "test"
    }
}
