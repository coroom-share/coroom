use crate::ui::app::{App, Event, Message};
use crate::update::{
    Channel, Failure, NoticeOnly, Package, Progress, ProtocolGap, Release, Updater,
};

const CURRENT: &str = "2.0.6";

pub(crate) fn release() -> Release {
    let mut release = Release::new("2.1.0");
    let name = Package::WindowsZip.asset_name("2.1.0");
    release.assets.push(coroom_session::update::Asset {
        url: format!("{}v2.1.0/{name}", coroom_session::update::DOWNLOADS),
        name,
        size: 61_000_000,
        sha256: Some([7; 32]),
    });
    release
}

fn progress() -> Progress {
    Progress::bytes(20_740_000, 61_000_000)
}

fn downloading_updater() -> Updater {
    let mut updater = Updater::new(Channel::Package(Package::WindowsZip), true);
    updater.found(Some(release()));
    updater.progress(updater.generation(), progress());
    updater
}

fn set(app: &mut App, updater: Updater) {
    app.version = CURRENT;
    app.update.updater = updater;
    app.update.checking = false;
    app.update.error = None;
    app.settings.updates.last_check = Some(crate::update::unix_now() - 3 * 3600);
}

pub(crate) fn up_to_date(app: &mut App) {
    set(
        app,
        Updater::new(Channel::Package(Package::WindowsZip), true),
    );
}

pub(crate) fn checking(app: &mut App) {
    up_to_date(app);
    app.update.checking = true;
}

pub(crate) fn downloading(app: &mut App) {
    set(app, downloading_updater());
}

pub(crate) fn paused(app: &mut App) {
    let mut updater = downloading_updater();
    updater.set_room_open(true);
    set(app, updater);
}

pub(crate) fn ready(app: &mut App, room: bool) {
    let mut updater = downloading_updater();
    updater.finished(updater.generation(), Ok(()));
    updater.set_room_open(room);
    set(app, updater);
}

pub(crate) fn failed(app: &mut App) {
    let mut updater = downloading_updater();
    updater.finished(
        updater.generation(),
        Err(Failure::Failed(crate::update::UpdateError::Network(
            "GitHub did not respond in time".to_owned(),
        ))),
    );
    set(app, updater);
}

pub(crate) fn unwritable(app: &mut App) {
    let mut updater = downloading_updater();
    updater.finished(
        updater.generation(),
        Err(Failure::Unwritable(r"C:\Program Files\coroom".to_owned())),
    );
    set(app, updater);
}

pub(crate) fn install_failed(app: &mut App) {
    let mut updater = Updater::new(Channel::Package(Package::WindowsZip), true);
    updater.block("2.1.0", "no se pudo apartar coroom.exe: acceso denegado");
    updater.found(Some(release()));
    set(app, updater);
}

pub(crate) fn msix(app: &mut App) {
    let mut updater = Updater::new(Channel::Notice(NoticeOnly::Msix), true);
    updater.found(Some(release()));
    set(app, updater);
}

pub(crate) fn protocol(app: &mut App, newer: bool) {
    let client = coroom_transport::proto::PROTOCOL_VERSION;
    let gap = if newer {
        ProtocolGap::ClientOlder {
            server: client + 1,
            client,
        }
    } else {
        ProtocolGap::ServerOlder {
            server: client - 1,
            client,
        }
    };
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: None,
        online: false,
    }));
    app.update.protocol = Some(("coroom.example.com".to_owned(), gap));
}
