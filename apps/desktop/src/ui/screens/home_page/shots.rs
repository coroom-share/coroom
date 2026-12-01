use std::time::Duration;

use super::Msg;
use crate::ui::app::{App, Event, Invitation, Message, Page};
use crate::ui::screens::updates::shots as updates;
use crate::ui::shots::{Builder, signed_in};
use coroom_transport::proto::api::Friends;
use coroom_transport::proto::signal::Activity;

fn ago(app: &App, secs: u64) -> std::time::Instant {
    app.now
        .checked_sub(Duration::from_secs(secs))
        .unwrap_or(app.now)
}

pub(crate) fn home(app: &mut App) {
    signed_in(app, Page::Home);
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: Some(12.0),
        online: true,
    }));
    app.update(Message::Event(Event::Activity {
        user: 2,
        activity: Activity::Hosting,
    }));
    app.update(Message::Event(Event::Activity {
        user: 3,
        activity: Activity::Playing,
    }));
    app.invitations = vec![Invitation {
        from_user: 2,
        from_name: "Bea".to_owned(),
        code: "K7Q2MZ".to_owned(),
    }];
    app.home.invited_at.insert(2, ago(app, 8));
    app.home.friends_updated = Some(ago(app, 2));
    app.update.updater = crate::update::Updater::new(
        crate::update::Channel::Notice(crate::update::NoticeOnly::Unpackaged),
        true,
    );
    app.update
        .updater
        .found(Some(crate::update::Release::new(&next_minor())));
}

pub(crate) fn next_minor() -> String {
    let current = env!("CARGO_PKG_VERSION");
    let mut parts = current
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    format!("{major}.{}.0", minor + 1)
}

pub(crate) fn home_asked(app: &mut App) {
    home(app);
    app.invitations.clear();
    app.home.invited_at.clear();
    app.update(Message::Home(Msg::AskToJoin(2)));
    app.home.asked_at.insert(2, ago(app, 4));
    app.toasts.clear();
}

pub(crate) fn home_empty(app: &mut App) {
    signed_in(app, Page::Home);
    app.update(Message::Event(Event::Friends(Ok(Friends {
        friends: Vec::new(),
        incoming: Vec::new(),
        outgoing: Vec::new(),
    }))));
    app.home.friends_updated = Some(ago(app, 5));
    app.usage = None;
}

pub(crate) fn home_offline(app: &mut App) {
    signed_in(app, Page::Home);
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: None,
        online: false,
    }));
    app.home.friends_updated = Some(ago(app, 75));
}

fn home_narrow(app: &mut App) {
    home(app);
    app.window = iced_core::Size::new(
        crate::ui::shots::NARROW.0 as f32,
        crate::ui::shots::NARROW.1 as f32,
    );
    app.update(Message::Event(Event::OwnRooms(vec![
        coroom_transport::proto::signal::OwnRoom {
            code: "H4W9TC".to_owned(),
            device: "Sobremesa".to_owned(),
        },
    ])));
}

fn home_code(app: &mut App) {
    home_empty(app);
    app.update(Message::Home(Msg::Code("w3rn7p".to_owned())));
}

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("05-home", home),
    ("05-home-narrow", home_narrow),
    ("05-home-asked", home_asked),
    ("06-home-empty", home_empty),
    ("06-home-code", home_code),
    ("06-home-no-server", home_offline),
    ("05-home-version-ready", |app| {
        home_update(app);
        updates::ready(app, false);
    }),
    ("05-home-version-ready-with-room", |app| {
        crate::ui::screens::host::shots::host_room_join_request(app);
        app.update(Message::Navigate(Page::Home));
        updates::ready(app, true);
    }),
    ("05-home-version-failed", |app| {
        home_update(app);
        updates::failed(app);
    }),
    ("05-home-version-folder", |app| {
        home_update(app);
        updates::unwritable(app);
    }),
    ("05-home-version-not-installed", |app| {
        home_update(app);
        updates::install_failed(app);
    }),
    ("05-home-version-old-app", |app| {
        home_update(app);
        updates::ready(app, false);
        updates::protocol(app, true);
    }),
    ("05-home-version-old-app-downloading", |app| {
        home_update(app);
        updates::downloading(app);
        app.update.updater.update_now();
        updates::protocol(app, true);
    }),
    ("05-home-version-old-server", |app| {
        home_update(app);
        updates::up_to_date(app);
        updates::protocol(app, false);
    }),
];

fn home_update(app: &mut App) {
    home(app);
    app.invitations.clear();
    app.home.invited_at.clear();
}
