use super::*;

#[test]
fn tokens_are_kept_per_source_kind() {
    let dir = tempfile::tempdir().expect("directory");
    let path = dir.path().join(RESTORE_TOKENS_FILE);
    assert_eq!(RestoreTokens::load(&path), RestoreTokens::default());

    let mut tokens = RestoreTokens::default();
    tokens.set(ShareKind::Screen, Some("screen".to_owned()));
    tokens.save(&path).expect("guardar");
    let loaded = RestoreTokens::load(&path);
    assert_eq!(loaded.get(ShareKind::Screen), Some("screen"));
    assert_eq!(
        loaded.get(ShareKind::App),
        None,
        "the window has its own token"
    );

    let mut tokens = loaded;
    tokens.set(ShareKind::App, Some("window".to_owned()));
    tokens.set(ShareKind::Screen, None);
    tokens.save(&path).expect("guardar");
    let loaded = RestoreTokens::load(&path);
    assert_eq!(loaded.get(ShareKind::Screen), None);
    assert_eq!(loaded.get(ShareKind::App), Some("window"));
    assert!(!loaded.is_empty());

    let mut tokens = loaded;
    tokens.set(ShareKind::App, Some(String::new()));
    assert!(tokens.is_empty());
}

#[test]
fn forgetting_everything_removes_the_file() {
    let dir = tempfile::tempdir().expect("directory");
    let path = dir.path().join(RESTORE_TOKENS_FILE);
    let mut tokens = RestoreTokens::default();
    tokens.set(ShareKind::Screen, Some("screen".to_owned()));
    tokens.save(&path).expect("guardar");
    assert!(path.exists());
    RestoreTokens::default().save(&path).expect("delete");
    assert!(!path.exists());
    RestoreTokens::default()
        .save(&path)
        .expect("deleting what does not exist is not an error");
}

#[cfg(unix)]
#[test]
fn the_file_is_only_readable_by_the_user() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("directory");
    let path = dir.path().join("anidado").join(RESTORE_TOKENS_FILE);
    let mut tokens = RestoreTokens::default();
    tokens.set(ShareKind::App, Some("window".to_owned()));
    tokens.save(&path).expect("guardar");
    let mode = std::fs::metadata(&path)
        .expect("metadatos")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "permissions {mode:o}");
    tokens.set(ShareKind::Screen, Some("screen".to_owned()));
    tokens.save(&path).expect("guardar");
    let mode = std::fs::metadata(&path)
        .expect("metadatos")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "permissions {mode:o}");
    assert!(
        std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .all(|entry| entry.unwrap().file_name() == RESTORE_TOKENS_FILE),
        "no stray temporary files"
    );
}

#[test]
fn a_corrupt_file_means_no_tokens() {
    let dir = tempfile::tempdir().expect("directory");
    let path = dir.path().join(RESTORE_TOKENS_FILE);
    std::fs::write(&path, "{ this is not JSON").expect("write");
    assert_eq!(RestoreTokens::load(&path), RestoreTokens::default());
    std::fs::write(&path, "[1, 2, 3]").expect("write");
    assert_eq!(RestoreTokens::load(&path), RestoreTokens::default());
    std::fs::write(&path, r#"{"screen": "screen-token", "future": true}"#).expect("write");
    assert_eq!(
        RestoreTokens::load(&path).get(ShareKind::Screen),
        Some("screen-token")
    );
}
