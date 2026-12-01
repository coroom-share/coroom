use std::time::{Duration, Instant};

use super::*;

fn recorder() -> (Arc<Mutex<Vec<UiEvent>>>, Emit) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let emit: Emit = Arc::new(move |event| lock(&sink).push(event));
    (events, emit)
}

fn config(dir: &Path, auto: bool) -> Config {
    Config {
        dir: dir.to_string_lossy().into_owned(),
        check: true,
        auto,
        interval_hours: 24,
        last_check: None,
        notice_only: false,
    }
}

const NEXT: &str = "99.0.0";

fn release_in(dir: &Path) -> Release {
    let mut release = Release::new(NEXT);
    let name = Package::AndroidApk.asset_name(NEXT);
    std::fs::create_dir_all(dir).expect("folder");
    let path = dir.join(&name);
    std::fs::write(&path, b"Example APK").expect("write");
    release.assets.push(shared::Asset {
        url: format!("{}v{NEXT}/{name}", shared::DOWNLOADS),
        name,
        size: 14,
        sha256: Some(shared::sha256_file(&path).expect("sha")),
    });
    release
}

fn wait_for(updates: &Updates, stage: &str) -> UpdateView {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let view = updates.view();
        if view.stage == stage || Instant::now() > deadline {
            return view;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn checks_only_when_due_and_enabled() {
    let dir = tempfile::tempdir().expect("folder");
    let updates = Arc::new(Updates::default());
    let (_, emit) = recorder();
    assert!(!updates.check_with(false, &emit, || Ok(None)));
    updates.configure(config(dir.path(), false), &emit);
    assert!(updates.check_with(false, &emit, || Ok(Some(Release::new(NEXT)))));
    let view = updates.view();
    assert_eq!(
        view.stage, "notice",
        "without automatic updates, only the notice"
    );
    assert_eq!(view.version.as_deref(), Some(NEXT));
    assert!(view.last_check.is_some());
    assert!(!updates.check_with(false, &emit, || panic!("not due")));
    assert!(updates.check_with(true, &emit, || Err("no network".to_owned())));
    assert_eq!(
        updates.view().check_error.map(|sentence| sentence.id),
        Some("error_update_network")
    );
    assert_eq!(updates.view().version.as_deref(), Some(NEXT));
    updates.set_enabled(false, &emit);
    assert_eq!(updates.view().stage, "idle");
    assert_eq!(updates.view().version, None);
}

#[test]
fn downloads_verifies_and_installs_without_a_room() {
    let dir = tempfile::tempdir().expect("folder");
    let release = release_in(dir.path());
    let updates = Arc::new(Updates::default());
    let (events, emit) = recorder();
    updates.configure(config(dir.path(), true), &emit);
    updates.set_room_open(true, &emit);
    updates.check_with(false, &emit, || Ok(Some(release.clone())));
    assert_eq!(updates.view().stage, "paused");
    assert_eq!(updates.install(), Err(CANNOT_INSTALL.to_owned()));
    updates.set_room_open(false, &emit);
    let view = wait_for(&updates, "ready");
    assert_eq!(view.stage, "ready", "{view:?}");
    assert!(view.can_install);
    let apk = dir.path().join(Package::AndroidApk.asset_name(NEXT));
    assert_eq!(updates.install(), Ok(apk.to_string_lossy().into_owned()));
    updates.set_room_open(true, &emit);
    assert!(!updates.view().can_install);
    assert_eq!(updates.install(), Err(CANNOT_INSTALL.to_owned()));
    assert!(
        lock(&events)
            .iter()
            .any(|event| matches!(event, UiEvent::Update(view) if view.stage == "ready"))
    );
}

#[test]
fn update_now_installs_when_the_download_ends() {
    let dir = tempfile::tempdir().expect("folder");
    let release = release_in(dir.path());
    let updates = Arc::new(Updates::default());
    let (events, emit) = recorder();
    updates.configure(config(dir.path(), false), &emit);
    updates.check_with(false, &emit, || Ok(Some(release.clone())));
    assert_eq!(updates.view().stage, "notice");
    updates.update_now(&emit);
    assert_eq!(updates.view().stage, "notice");
    updates.set_auto(true, &emit);
    updates.update_now(&emit);
    let deadline = Instant::now() + Duration::from_secs(20);
    let apk = dir.path().join(Package::AndroidApk.asset_name(NEXT));
    let installed = loop {
        let found = lock(&events).iter().any(
            |event| matches!(event, UiEvent::UpdateInstall { path } if Path::new(path) == apk),
        );
        if found || Instant::now() > deadline {
            break found;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(installed, "it installs once ready");
}

#[test]
fn a_newer_downloaded_apk_is_offered_again_and_old_ones_go() {
    let dir = tempfile::tempdir().expect("folder");
    let old = dir.path().join(Package::AndroidApk.asset_name("0.0.1"));
    let partial = dir
        .path()
        .join(format!("{}.part", Package::AndroidApk.asset_name(CURRENT)));
    std::fs::write(&old, b"viejo").expect("write");
    std::fs::write(&partial, b"a medias").expect("write");
    assert_eq!(newest_apk(dir.path()), None);
    let release = release_in(dir.path());
    assert_eq!(newest_apk(dir.path()), shared::Version::parse(NEXT));
    let updates = Arc::new(Updates::default());
    let (_, emit) = recorder();
    let mut config = config(dir.path(), true);
    config.last_check = Some(shared::unix_now());
    updates.configure(config, &emit);
    assert!(
        !old.exists() && !partial.exists(),
        "this version and older ones are deleted"
    );
    assert!(updates.check_with(false, &emit, || Ok(Some(release.clone()))));
    assert_eq!(wait_for(&updates, "ready").stage, "ready");
}

#[test]
fn a_release_without_the_apk_yet_is_quiet() {
    let dir = tempfile::tempdir().expect("folder");
    let updates = Arc::new(Updates::default());
    let (_, emit) = recorder();
    updates.configure(config(dir.path(), true), &emit);
    updates.check_with(false, &emit, || Ok(Some(Release::new(NEXT))));
    let deadline = Instant::now() + Duration::from_secs(20);
    while updates.view().stage != "idle" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    let view = updates.view();
    assert_eq!(view.stage, "idle", "{view:?}");
    assert_eq!(view.error, None);
    assert_eq!(lock(&updates.state).updater.recheck_hours(24), 1);
}

#[test]
fn a_metered_network_waits_unless_asked() {
    let dir = tempfile::tempdir().expect("folder");
    let release = release_in(dir.path());
    let updates = Arc::new(Updates::default());
    let (_, emit) = recorder();
    updates.configure(config(dir.path(), true), &emit);
    updates.set_metered(true, &emit);
    updates.check_with(false, &emit, || Ok(Some(release.clone())));
    let view = updates.view();
    assert_eq!(view.stage, "paused");
    assert_eq!(view.waiting, Some("metered"));
    updates.update_now(&emit);
    assert_eq!(wait_for(&updates, "ready").stage, "ready");
}

mod more;
