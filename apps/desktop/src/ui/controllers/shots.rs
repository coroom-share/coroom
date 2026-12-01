use coroom_session::input::gamepad::{PadBus, PadKey, PadSource, Rejection, SeenPad, SeenState};

use super::{Msg, Snapshot};
use crate::ui::app::{App, Message};
use crate::ui::screens::settings::SettingsPage;
use crate::ui::screens::settings::shots::settings_page;
use crate::ui::shots::Builder;

fn pad(name: &str, product: u16, bus: PadBus, state: SeenState) -> SeenPad {
    SeenPad {
        key: PadKey {
            vendor: 0x1234,
            product,
            name: name.to_owned(),
        },
        bus,
        source: PadSource::System,
        state,
        last_input: None,
    }
}

fn seen(app: &mut App, seen: Vec<SeenPad>) {
    settings_page(app, SettingsPage::Gamepads);
    app.update(Message::Controllers(Msg::Seen(Some(Snapshot {
        seen,
        unreadable: false,
    }))));
}

pub(crate) fn sending(app: &mut App) {
    app.update(Message::Controllers(Msg::Seen(Some(Snapshot {
        seen: vec![pad(
            crate::ui::shots::sample("Sample controller", "Mando de ejemplo"),
            1,
            PadBus::Usb,
            SeenState::Active,
        )],
        unreadable: false,
    }))));
}

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("19-settings-controllers", |app| {
        seen(
            app,
            vec![
                SeenPad {
                    last_input: Some(app.now),
                    ..pad(
                        crate::ui::shots::sample("Sample controller", "Mando de ejemplo"),
                        1,
                        PadBus::Usb,
                        SeenState::Active,
                    )
                },
                pad(
                    crate::ui::shots::sample("Sample controller 2", "Mando de ejemplo 2"),
                    2,
                    PadBus::Bluetooth,
                    SeenState::Ready,
                ),
                pad(
                    "Volante de ejemplo",
                    3,
                    PadBus::Unknown,
                    SeenState::Rejected(Rejection::NeedsChoice),
                ),
                pad(
                    crate::ui::shots::sample("Sample controller 3", "Mando de ejemplo 3"),
                    4,
                    PadBus::Usb,
                    SeenState::Rejected(Rejection::CannotOpen),
                ),
            ],
        );
    }),
    ("19-settings-controllers-none", |app| seen(app, Vec::new())),
    ("19-settings-controllers-unread", |app| {
        settings_page(app, SettingsPage::Gamepads);
        app.update(Message::Controllers(Msg::Seen(Some(Snapshot {
            seen: Vec::new(),
            unreadable: true,
        }))));
    }),
];
