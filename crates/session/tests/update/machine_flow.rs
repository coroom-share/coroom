use coroom_session::update::{
    Channel, Command, Failure, HomeNotice, NoticeOnly, Stage, UpdateError, Updater,
};

use crate::machine::{download, release, zip};

#[test]
fn download_and_update_restarts_only_if_no_room_opened_meanwhile() {
    let mut up = zip();
    up.set_auto(false);
    up.found(Some(release("2.1.0")));
    assert_eq!(up.stage(), &Stage::Notice);
    assert!(up.update_now().is_empty());
    assert!(!up.restart_when_ready());

    let mut up = zip();
    up.found(Some(release("2.1.0")));
    up.finished(
        1,
        Err(Failure::Failed(UpdateError::Network(
            "no network".to_owned(),
        ))),
    );
    assert_eq!(up.update_now(), [download("2.1.0", 2)]);
    assert!(up.restart_when_ready());
    assert_eq!(up.finished(2, Ok(())), [Command::Restart]);

    let mut up = zip();
    up.found(Some(release("2.1.0")));
    up.update_now();
    assert!(up.restart_when_ready());
    assert_eq!(up.set_room_open(true), [Command::Pause]);
    assert!(!up.restart_when_ready());
    assert_eq!(up.set_room_open(false), [download("2.1.0", 2)]);
    assert!(up.finished(2, Ok(())).is_empty());
    assert_eq!(up.stage(), &Stage::Ready);

    let mut up = zip();
    up.found(Some(release("2.1.0")));
    up.update_now();
    up.set_room_open(true);
    assert!(up.finished(1, Ok(())).is_empty());
    assert!(up.set_room_open(false).is_empty());
    assert!(up.can_restart());
}

#[test]
fn auto_off_or_notice_only_packages_just_announce() {
    let mut up = Updater::new(Channel::Notice(NoticeOnly::Msix), true);
    assert!(up.found(Some(release("2.1.0"))).is_empty());
    assert_eq!(up.stage(), &Stage::Notice);
    assert_eq!(up.home_notice(), HomeNotice::Available);
    assert!(up.update_now().is_empty());

    let mut up = Updater::new(Channel::Flatpak, false);
    assert!(up.found(Some(release("2.1.0"))).is_empty());
    assert_eq!(up.stage(), &Stage::Notice);
    assert_eq!(up.set_auto(true), [download("2.1.0", 1)]);
    assert_eq!(up.set_auto(false), [Command::Pause, Command::Discard]);
    assert_eq!(up.stage(), &Stage::Notice);
}

#[test]
fn failures_are_retried_on_the_next_check_or_by_hand() {
    let mut up = zip();
    up.found(Some(release("2.1.0")));
    assert!(
        up.finished(
            1,
            Err(Failure::Failed(UpdateError::Network(
                "GitHub did not respond in time".into()
            )))
        )
        .is_empty()
    );
    assert_eq!(
        up.home_notice(),
        HomeNotice::Failed(UpdateError::Network(
            "GitHub did not respond in time".into()
        ))
    );
    assert_eq!(up.retry(), [download("2.1.0", 2)]);
    up.finished(
        2,
        Err(Failure::Unwritable("C:\\Program Files\\coroom".into())),
    );
    assert_eq!(
        up.home_notice(),
        HomeNotice::Unwritable("C:\\Program Files\\coroom".into())
    );
    assert_eq!(
        up.found(Some(release("2.1.0"))),
        [download("2.1.0", 3)],
        "the next check retries"
    );
}

#[test]
fn a_package_not_uploaded_yet_is_quiet_and_rechecked_soon() {
    let mut up = zip();
    assert_eq!(up.recheck_hours(24), 24);
    up.found(Some(release("2.1.0")));
    assert!(up.finished(1, Err(Failure::Later)).is_empty());
    assert_eq!(up.stage(), &Stage::Idle);
    assert_eq!(up.home_notice(), HomeNotice::None, "not an error");
    assert_eq!(up.recheck_hours(24), 1);
    assert_eq!(up.found(Some(release("2.1.0"))), [download("2.1.0", 2)]);
    assert_eq!(up.recheck_hours(24), 24);
}

#[test]
fn a_flatpak_without_a_repository_only_announces() {
    let mut up = Updater::new(Channel::Flatpak, true);
    up.found(Some(release("2.1.0")));
    assert!(up.finished(1, Err(Failure::Unsupported)).is_empty());
    assert_eq!(up.home_notice(), HomeNotice::Available);
    assert!(!up.installs());
    assert!(up.found(Some(release("2.2.0"))).is_empty());
    assert_eq!(up.stage(), &Stage::Notice);
}

#[test]
fn a_version_that_failed_to_install_is_only_retried_by_hand() {
    let mut up = zip();
    up.block("2.1.0", "in use");
    assert!(up.found(Some(release("2.1.0"))).is_empty());
    assert_eq!(up.home_notice(), HomeNotice::InstallFailed("in use".into()));
    assert!(
        up.found(Some(release("2.1.0"))).is_empty(),
        "not even the next day"
    );
    assert_eq!(up.retry(), [download("2.1.0", 1)]);
    let mut up = zip();
    up.block("2.1.0", "in use");
    assert_eq!(up.found(Some(release("2.2.0"))), [download("2.2.0", 1)]);
}

#[test]
fn a_newer_release_replaces_the_ready_one_and_disabling_forgets_it() {
    let mut up = zip();
    up.found(Some(release("2.1.0")));
    up.finished(1, Ok(()));
    assert_eq!(
        up.found(Some(release("2.2.0"))),
        [Command::Discard, download("2.2.0", 3)]
    );
    assert!(up.found(None).is_empty(), "the running download goes on");
    assert_eq!(up.disable(), [Command::Pause, Command::Discard]);
    assert_eq!(up.stage(), &Stage::Idle);
    assert!(up.release().is_none());
    assert!(up.finished(3, Ok(())).is_empty());
    assert_eq!(up.stage(), &Stage::Idle);
}
