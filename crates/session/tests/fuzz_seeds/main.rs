use std::fs;
use std::path::Path;

mod api;
mod common;
mod control;
mod crypto;
mod input;
mod media;
mod png;
mod signal;
mod update;

use common::Seeds;

#[test]
#[ignore = "writes fuzz/seeds; run by hand or in fuzz.yml"]
fn fuzz_seeds() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds");
    let _ = fs::remove_dir_all(&root);
    let mut seeds = Seeds { root, written: 0 };
    let payload: Vec<u8> = (0..300u32).map(|i| (i * 7) as u8).collect();
    media::media(&mut seeds, &payload);
    media::audio(&mut seeds);
    input::input(&mut seeds);
    crypto::sframe(&mut seeds, &payload);
    let (key_package, commit) = crypto::mls(&mut seeds);
    control::control(&mut seeds);
    signal::signal(&mut seeds, &key_package, &commit);
    signal::relay(&mut seeds);
    api::api(&mut seeds);
    png::avatar(&mut seeds);
    png::codec(&mut seeds);
    update::update(&mut seeds);
    println!("{} seeds in fuzz/seeds", seeds.written);
    assert!(seeds.written >= 50, "{} seeds", seeds.written);
}
