use super::*;

#[test]
fn levels_halve_down_to_thirty_two_pixels() {
    let sides: Vec<u32> = levels(&photo(256, 256))
        .iter()
        .map(RgbaImage::width)
        .collect();
    assert_eq!(sides, vec![256, 128, 64, 32]);
    let sides: Vec<u32> = levels(&photo(40, 40))
        .iter()
        .map(RgbaImage::width)
        .collect();
    assert_eq!(sides, vec![40]);
}

#[test]
fn the_disk_cache_only_returns_what_was_asked_for() {
    let dir = tempfile::tempdir().expect("directory");
    let cache = DiskCache::in_data_dir(dir.path());
    let png = prepare(&encoded(&photo(64, 64), ImageFormat::Png)).expect("prepared");
    let version = avatar_version(&sha256(&png));
    assert_eq!(cache.load(version), None);
    assert!(
        cache.store(version + 1, &png).is_err(),
        "another version is not saved"
    );
    cache.store(version, &png).expect("guardar");
    assert_eq!(cache.load(version), Some(png.clone()));
    let path = cache.path(version);
    let mut damaged = png.clone();
    damaged[40] ^= 1;
    std::fs::write(&path, damaged).expect("estropear");
    assert_eq!(cache.load(version), None);
    assert!(!path.exists());
}

#[test]
fn the_disk_cache_keeps_the_newest_files() {
    let dir = tempfile::tempdir().expect("directory");
    let cache = DiskCache::in_data_dir(dir.path());
    let mut versions = Vec::new();
    for seed in 0..5u8 {
        let mut image = photo(32, 32);
        image.get_pixel_mut(0, 0).0 = [seed, seed, seed, 255];
        let png = encode_png(&image);
        let version = avatar_version(&sha256(&png));
        cache.store(version, &png).expect("guardar");
        let file = std::fs::File::options()
            .write(true)
            .open(cache.path(version))
            .expect("open");
        let when = std::time::SystemTime::UNIX_EPOCH
            + std::time::Duration::from_secs(1_000 + u64::from(seed));
        file.set_modified(when).expect("fecha");
        versions.push(version);
    }
    cache.prune(2);
    let kept: Vec<bool> = versions.iter().map(|v| cache.load(*v).is_some()).collect();
    assert_eq!(kept, vec![false, false, false, true, true]);
}
