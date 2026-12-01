use super::*;

#[test]
fn a_build_that_cannot_install_only_announces() {
    let dir = tempfile::tempdir().expect("folder");
    let updates = Arc::new(Updates::default());
    let (_, emit) = recorder();
    let mut config = config(dir.path(), true);
    config.notice_only = true;
    updates.configure(config, &emit);
    updates.check_with(false, &emit, || Ok(Some(release_in(dir.path()))));
    assert_eq!(updates.view().stage, "notice");
}

#[test]
fn extra_checks_are_rate_limited() {
    let dir = tempfile::tempdir().expect("folder");
    let updates = Arc::new(Updates::default());
    let (_, emit) = recorder();
    assert!(!updates.check_extra_with(&emit, || panic!("off")));
    let mut config = config(dir.path(), false);
    config.last_check = Some(shared::unix_now());
    updates.configure(config, &emit);
    assert!(updates.check_extra_with(&emit, || Err("no network".to_owned())));
    assert!(!updates.check_extra_with(&emit, || panic!("within an hour")));
}

#[test]
fn network_checks_stay_quiet_while_checking_is_off() {
    let updates = Arc::new(Updates::default());
    let (events, emit) = recorder();
    assert!(!updates.check(false, &emit));
    assert!(!updates.check_extra(&emit));
    assert!(lock(&events).is_empty());
}

#[test]
fn retry_publishes_the_state_and_leaves_an_idle_updater_idle() {
    let updates = Arc::new(Updates::default());
    let (events, emit) = recorder();
    updates.retry(&emit);
    assert_eq!(updates.view().stage, "idle");
    assert!(matches!(
        lock(&events).as_slice(),
        [UiEvent::Update(view)] if view.stage == "idle"
    ));
}

#[test]
fn a_release_without_the_apk_is_missing_not_failed() {
    let dir = tempfile::tempdir().expect("folder");
    let control = DownloadControl::new();
    let result = download_apk(&Release::new(NEXT), dir.path(), &control, &mut |_| {});
    assert!(matches!(result, Err(DownloadError::Missing)));
}

#[test]
fn protocol_gaps_name_who_is_behind() {
    assert_eq!(
        gap_kind(shared::ProtocolGap::ClientOlder {
            server: 5,
            client: 4
        }),
        ("client_older", 5, 4)
    );
    assert_eq!(
        gap_kind(shared::ProtocolGap::ServerOlder {
            server: 3,
            client: 4
        }),
        ("server_older", 3, 4)
    );
}

#[test]
fn partial_downloads_are_recognised() {
    assert_eq!(
        apk_version("coroom-2.1.0-android.apk.0123456789abcdef.part"),
        shared::Version::parse("2.1.0")
    );
    assert_eq!(apk_version("coroom-2.1.0-android.apk.other"), None);
}
