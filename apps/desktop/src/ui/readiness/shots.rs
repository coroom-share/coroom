use coroom_session::input::gamepad::{PadChoice, PadKey};
use coroom_session::readiness::{Check, CheckState, Failure, Readiness, Side};

use coroom_session::remote::JoinFailure;

use super::Msg;
use crate::ui::app::Event;
use crate::ui::app::{App, Message};
use crate::ui::screens::home::Msg as HomeMsg;
use crate::ui::screens::home::shots::home;
use crate::ui::screens::settings::SettingsPage;
use crate::ui::screens::settings::shots::settings_page;
use crate::ui::shots::Builder;

pub(crate) fn results(app: &mut App, changes: Vec<(Check, CheckState)>) {
    app.settings.input.pad = PadChoice::Pad(PadKey {
        vendor: 0x1234,
        product: 1,
        name: crate::ui::shots::sample("Sample controller", "Mando de ejemplo").to_owned(),
    });
    let mut readiness = Readiness::default();
    for check in Check::HOST.iter().chain(Check::GUEST.iter()) {
        readiness.set(*check, CheckState::Ready);
    }
    for (check, state) in changes {
        readiness.set(check, state);
    }
    app.update(Message::Readiness(Msg::Results(readiness)));
}

fn help(app: &mut App, changes: Vec<(Check, CheckState)>) {
    settings_page(app, SettingsPage::Help);
    results(app, changes);
}

fn join_failed(app: &mut App, failure: JoinFailure) {
    home(app);
    app.update(Message::Home(HomeMsg::Code("W3RN7P".to_owned())));
    app.update(Message::Home(HomeMsg::Join));
    app.update(Message::Event(Event::JoinFailed(failure)));
}

fn failed(failure: Failure) -> CheckState {
    CheckState::Failed(failure)
}

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("18-help-ready", |app| help(app, Vec::new())),
    ("18-help-failures", |app| {
        let output = Failure::AudioDeviceMissing {
            output: true,
            name: "Headphones".to_owned(),
        };
        help(
            app,
            vec![
                (
                    Check::RemoteControl,
                    failed(Failure::RemoteControlNotAllowed),
                ),
                (Check::VideoEncoder, CheckState::Checking),
                (
                    Check::VirtualControllers,
                    failed(Failure::NoVirtualControllers),
                ),
                (Check::GuestAudio, failed(output)),
            ],
        )
    }),
    ("18-help-join-failures", |app| {
        help(
            app,
            vec![
                (Check::RemoteControl, failed(Failure::RemoteControlRefused)),
                (Check::ControllerChosen, failed(Failure::NoController)),
                (
                    Check::ControllersReadable,
                    failed(Failure::ControllersUnreadable),
                ),
                (Check::VideoDecoder, failed(Failure::NoVideoDecoder)),
            ],
        )
    }),
    ("18-help-checking", |app| {
        settings_page(app, SettingsPage::Help);
        app.update(Message::Readiness(Msg::CheckAgain));
    }),
    ("18-home-pending", |app| {
        home(app);
        results(
            app,
            vec![
                (
                    Check::VirtualControllers,
                    failed(Failure::NoVirtualControllers),
                ),
                (Check::VideoDecoder, failed(Failure::NoVideoDecoder)),
            ],
        );
    }),
    ("18-help-marked", |app| {
        home(app);
        results(
            app,
            vec![
                (
                    Check::RemoteControl,
                    failed(Failure::RemoteControlNotAllowed),
                ),
                (Check::VideoEncoder, failed(Failure::NoVideoEncoder)),
            ],
        );
        app.update(Message::Readiness(Msg::Open(Side::Host)));
    }),
    ("18-join-no-room", |app| {
        join_failed(app, JoinFailure::NoRoom)
    }),
    ("18-join-full", |app| join_failed(app, JoinFailure::Full)),
    ("18-join-silent", |app| {
        join_failed(app, JoinFailure::ServerSilent)
    }),
    ("18-join-identity", |app| {
        join_failed(app, JoinFailure::IdentityChanged)
    }),
    ("18-help-copied", |app| {
        help(app, Vec::new());
        app.update(Message::Readiness(Msg::CopyReport));
    }),
];
