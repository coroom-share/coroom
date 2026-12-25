use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

mod api;
mod chat;
mod common;
mod control;
mod crypto;
mod input;
mod media;
mod picture;
mod png;
mod signal;
mod update;

use common::Seeds;

const RANDOM: &str = "crypto_mls";

fn write_all(root: PathBuf) -> usize {
    let mut seeds = Seeds { root, written: 0 };
    let payload: Vec<u8> = (0..300u32).map(|i| (i * 7) as u8).collect();
    media::media(&mut seeds, &payload);
    media::audio(&mut seeds);
    input::input(&mut seeds);
    crypto::sframe(&mut seeds, &payload);
    crypto::mls(&mut seeds);
    control::control(&mut seeds);
    chat::chat(&mut seeds);
    signal::signal(&mut seeds, &payload[..240], &payload[..180]);
    signal::relay(&mut seeds);
    api::api(&mut seeds);
    png::avatar(&mut seeds);
    png::codec(&mut seeds);
    picture::picture(&mut seeds);
    update::update(&mut seeds);
    seeds.written
}

fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for target in fs::read_dir(root).expect("seeds").flatten() {
        for seed in fs::read_dir(target.path()).expect("target").flatten() {
            let name = format!(
                "{}/{}",
                target.file_name().to_string_lossy(),
                seed.file_name().to_string_lossy()
            );
            out.insert(name, fs::read(seed.path()).expect("seed"));
        }
    }
    out
}

#[test]
#[ignore = "writes fuzz/seeds; run by hand"]
fn fuzz_seeds() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds");
    let _ = fs::remove_dir_all(&root);
    let written = write_all(root);
    println!("{written} seeds in fuzz/seeds");
    assert!(written >= 50, "{written} seeds");
}

#[test]
fn committed_seeds_match_the_generator() {
    let dir = tempfile::tempdir().expect("directory");
    write_all(dir.path().to_path_buf());
    let fresh = files(dir.path());
    let committed = files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds"));
    assert_eq!(
        committed.keys().collect::<Vec<_>>(),
        fresh.keys().collect::<Vec<_>>(),
        "seed names differ: run the fuzz_seeds test with --ignored"
    );
    for (name, bytes) in &fresh {
        if !name.starts_with(&format!("{RANDOM}/")) {
            assert!(
                committed[name] == *bytes,
                "{name} is stale: run the fuzz_seeds test with --ignored"
            );
        }
    }
}
