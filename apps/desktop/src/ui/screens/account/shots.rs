use super::Msg;
use crate::ui::app::{App, Event, Message, Page};
use crate::ui::shots::{Builder, signed_in};
use coroom_transport::proto::api::{Device, Devices};

pub(crate) fn account(app: &mut App) {
    signed_in(app, Page::Account);
    app.update(Message::Event(Event::ServerStatus {
        rtt_ms: Some(12.0),
        online: true,
    }));
    app.update(Message::Event(Event::Devices(Ok(Devices {
        devices: vec![
            Device {
                id: 1,
                name: crate::ui::shots::sample("Ana’s laptop", "Portátil de Ana").to_owned(),
                fingerprint: "a1".repeat(32),
                created_at: crate::ui::shots::unix_ago(std::time::Duration::from_secs(86_400 * 30)),
                last_seen_at: crate::ui::shots::unix_ago(std::time::Duration::ZERO),
            },
            Device {
                id: 2,
                name: "Sobremesa".to_owned(),
                fingerprint: "c3".repeat(32),
                created_at: crate::ui::shots::unix_ago(std::time::Duration::from_secs(86_400 * 90)),
                last_seen_at: crate::ui::shots::unix_ago(std::time::Duration::from_secs(3 * 3600)),
            },
        ],
        current: Some(1),
    }))));
    app.update(Message::Account(Msg::ToggleDetails));
    app.account_page.details_at = None;
    app.toasts.clear();
}

pub(crate) const BUILDERS: &[(&str, Builder)] = &[("07-account", account)];
