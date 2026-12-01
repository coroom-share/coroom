use coroom_session::update::{
    Channel, Command, HomeNotice, Package, Progress, Release, Stage, Updater, Wait,
};

pub fn zip() -> Updater {
    Updater::new(Channel::Package(Package::WindowsZip), true)
}

pub fn release(version: &str) -> Release {
    Release::new(version)
}

pub fn download(version: &str, generation: u64) -> Command {
    Command::Download {
        release: release(version),
        generation,
    }
}

#[test]
fn a_new_release_downloads_on_its_own_and_waits_to_restart() {
    let mut up = zip();
    assert_eq!(up.home_notice(), HomeNotice::None);
    assert_eq!(up.found(Some(release("2.1.0"))), [download("2.1.0", 1)]);
    assert_eq!(up.stage(), &Stage::Downloading(Progress::default()));
    assert_eq!(
        up.home_notice(),
        HomeNotice::None,
        "Home stays quiet while downloading"
    );
    up.progress(1, Progress::bytes(34, 100));
    assert_eq!(up.stage(), &Stage::Downloading(Progress::bytes(34, 100)));
    assert!(up.found(Some(release("2.1.0"))).is_empty());
    assert!(
        up.finished(1, Ok(())).is_empty(),
        "does not restart without asking"
    );
    assert_eq!(up.stage(), &Stage::Ready);
    assert_eq!(up.home_notice(), HomeNotice::Ready { can_restart: true });
    assert_eq!(up.restart(), Some(Command::Restart));
}

#[test]
fn opening_a_room_pauses_and_closing_it_resumes() {
    let mut up = zip();
    up.found(Some(release("2.1.0")));
    up.progress(1, Progress::bytes(34, 100));
    assert_eq!(up.set_room_open(true), [Command::Pause]);
    assert_eq!(up.stage(), &Stage::Paused(Progress::bytes(34, 100)));
    assert_eq!(up.waiting(), Some(Wait::Room));
    up.paused(1, Progress::bytes(35, 100));
    assert_eq!(up.stage(), &Stage::Paused(Progress::bytes(35, 100)));
    up.progress(1, Progress::bytes(40, 100));
    assert_eq!(up.stage(), &Stage::Paused(Progress::bytes(35, 100)));
    assert_eq!(up.set_room_open(false), [download("2.1.0", 2)]);
    assert_eq!(up.stage(), &Stage::Downloading(Progress::bytes(35, 100)));
}

#[test]
fn reports_of_an_older_download_are_ignored() {
    let mut up = zip();
    up.found(Some(release("2.1.0")));
    up.finished(1, Ok(()));
    assert_eq!(
        up.found(Some(release("2.2.0"))),
        [Command::Discard, download("2.2.0", 3)]
    );
    up.progress(1, Progress::bytes(90, 100));
    assert!(up.finished(1, Ok(())).is_empty());
    assert_eq!(up.stage(), &Stage::Downloading(Progress::default()));
    up.progress(3, Progress::bytes(10, 100));
    assert_eq!(up.stage(), &Stage::Downloading(Progress::bytes(10, 100)));
    up.finished(3, Ok(()));
    assert_eq!(up.stage(), &Stage::Ready);
}

#[test]
fn nothing_downloads_with_a_room_open() {
    let mut up = zip();
    up.set_room_open(true);
    assert!(up.found(Some(release("2.1.0"))).is_empty());
    assert!(matches!(up.stage(), Stage::Paused(_)));
    assert!(up.update_now().is_empty(), "not by hand either");
    assert_eq!(up.set_room_open(false), [download("2.1.0", 1)]);
}

#[test]
fn a_room_in_another_process_holds_the_download() {
    let mut up = zip();
    up.found(Some(release("2.1.0")));
    up.held(1, Progress::bytes(20, 100));
    assert_eq!(up.stage(), &Stage::Paused(Progress::bytes(20, 100)));
    assert_eq!(up.waiting(), Some(Wait::Room));
    up.resumed(1);
    assert_eq!(up.stage(), &Stage::Downloading(Progress::bytes(20, 100)));
    up.held(1, Progress::bytes(30, 100));
    assert_eq!(up.set_room_open(true), [Command::Pause]);
    up.paused(1, Progress::bytes(30, 100));
    assert_eq!(up.set_room_open(false), [download("2.1.0", 2)]);
}

#[test]
fn a_metered_network_holds_automatic_downloads_only() {
    let mut up = Updater::new(Channel::Package(Package::AndroidApk), true);
    up.set_metered(true);
    assert!(up.found(Some(release("2.1.0"))).is_empty());
    assert_eq!(up.waiting(), Some(Wait::Metered));
    assert_eq!(up.set_metered(false), [download("2.1.0", 1)]);
    assert_eq!(up.set_metered(true), [Command::Pause]);
    assert_eq!(up.update_now(), [download("2.1.0", 2)]);
    assert!(up.set_metered(false).is_empty());
    assert!(up.set_metered(true).is_empty(), "the manual one goes on");
}

#[test]
fn never_restarts_with_a_room_open() {
    let mut up = zip();
    up.found(Some(release("2.1.0")));
    up.finished(1, Ok(()));
    up.set_room_open(true);
    assert_eq!(up.restart(), None);
    assert!(!up.can_restart());
    assert_eq!(up.home_notice(), HomeNotice::Ready { can_restart: false });
    assert!(up.update_now().is_empty());
    assert!(
        up.set_room_open(false).is_empty(),
        "closing the room does not restart on its own"
    );
    assert_eq!(up.restart(), Some(Command::Restart));
}

#[test]
fn progress_is_a_fraction_with_its_size() {
    let p = Progress::bytes(20_740_000, 61_000_000);
    assert_eq!(p.percent(), 34);
    assert_eq!(p.total_bytes, Some(61_000_000));
    assert_eq!(Progress::bytes(5, 0).percent(), 0);
    assert_eq!(Progress::bytes(100, 100).percent(), 100);
}
