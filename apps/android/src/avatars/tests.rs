use super::*;

fn png(seed: u8) -> (Vec<u8>, u64) {
    let bytes = vec![0x89, b'P', b'N', b'G', seed, seed, seed];
    let version = avatar_version(&sha256(&bytes));
    (bytes, version)
}

fn no_network() -> Result<Option<Vec<u8>>, String> {
    panic!("a cached avatar does not hit the network")
}

#[test]
fn a_cached_avatar_is_returned_without_downloading() {
    let dir = tempfile::tempdir().expect("directory");
    let cache = AvatarCache::in_data_dir(dir.path());
    let (bytes, version) = png(1);
    let path = cache
        .get_or_fetch(7, version, || Ok(Some(bytes.clone())))
        .expect("download")
        .expect("has an avatar");
    assert_eq!(path, dir.path().join(format!("avatars/7-{version}.png")));
    assert_eq!(std::fs::read(&path).expect("read"), bytes);
    assert_eq!(
        cache.get_or_fetch(7, version, no_network).expect("cache"),
        Some(path)
    );
}

#[test]
fn a_new_version_removes_the_older_ones_of_that_user_only() {
    let dir = tempfile::tempdir().expect("directory");
    let cache = AvatarCache::in_data_dir(dir.path());
    let (old, old_version) = png(1);
    let (new, new_version) = png(2);
    let old_path = cache
        .get_or_fetch(7, old_version, || Ok(Some(old.clone())))
        .expect("old")
        .expect("avatar");
    let other = cache
        .get_or_fetch(8, old_version, || Ok(Some(old.clone())))
        .expect("another user's")
        .expect("avatar");
    let new_path = cache
        .get_or_fetch(7, new_version, || Ok(Some(new.clone())))
        .expect("new")
        .expect("avatar");
    assert!(new_path.exists());
    assert!(!old_path.exists(), "the old version is deleted");
    assert!(other.exists(), "another user's avatars stay");
    let names: Vec<_> = std::fs::read_dir(dir.path().join("avatars"))
        .expect("directory")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[test]
fn without_an_avatar_the_cached_ones_go_and_the_answer_is_none() {
    let dir = tempfile::tempdir().expect("directory");
    let cache = AvatarCache::in_data_dir(dir.path());
    let (bytes, version) = png(3);
    let path = cache
        .get_or_fetch(7, version, || Ok(Some(bytes.clone())))
        .expect("download")
        .expect("avatar");
    let (_, other_version) = png(4);
    assert_eq!(cache.get_or_fetch(7, other_version, || Ok(None)), Ok(None));
    assert!(!path.exists());
    assert_eq!(
        cache.get_or_fetch(7, other_version, || Err("no network".to_owned())),
        Err("no network".to_owned())
    );
}

#[test]
fn a_damaged_file_is_downloaded_again_and_a_changed_avatar_keeps_its_own_version() {
    let dir = tempfile::tempdir().expect("directory");
    let cache = AvatarCache::in_data_dir(dir.path());
    let (bytes, version) = png(5);
    let path = cache.path(7, version);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    std::fs::write(&path, b"estropeado").expect("write");
    let again = cache
        .get_or_fetch(7, version, || Ok(Some(bytes.clone())))
        .expect("download")
        .expect("avatar");
    assert_eq!(std::fs::read(&again).expect("read"), bytes);

    let (current, current_version) = png(6);
    let stale = version ^ 1;
    let got = cache
        .get_or_fetch(7, stale, || Ok(Some(current.clone())))
        .expect("download")
        .expect("avatar");
    assert_eq!(got, cache.path(7, current_version));
    assert!(!again.exists());
}
