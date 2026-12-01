use super::{Check, Failure, Msg, Section, Status};
use crate::ui::app::{App, Message};
use crate::ui::screens::home::shots::home;
use crate::ui::screens::settings::SettingsPage;
use crate::ui::screens::settings::shots::settings_page;
use crate::ui::shots::Builder;

fn all_ready() -> Vec<(Check, Status)> {
    [
        Check::RemoteControl,
        Check::Capture,
        Check::Encoder,
        Check::VirtualPads,
        Check::ShareAudio,
        Check::PadsRead,
        Check::Decoder,
        Check::JoinAudio,
    ]
    .into_iter()
    .map(|check| (check, Status::Ready(None)))
    .chain([(
        Check::Controller,
        Status::Ready(Some("Sample controller".to_owned())),
    )])
    .collect()
}

pub(crate) fn results(app: &mut App, changes: Vec<(Check, Status)>) {
    let mut all = all_ready();
    all.extend(changes);
    app.update(Message::Readiness(Msg::Results(all)));
}

fn help(app: &mut App, changes: Vec<(Check, Status)>) {
    settings_page(app, SettingsPage::Help);
    results(app, changes);
}

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("18-help-ready", |app| help(app, Vec::new())),
    ("18-help-failures", |app| {
        help(
            app,
            vec![
                (Check::RemoteControl, Status::Failed(Failure::NotAllowed)),
                (Check::Encoder, Status::Running),
                (Check::VirtualPads, Status::Failed(Failure::VirtualPads)),
                (Check::JoinAudio, Status::Failed(Failure::Headphones)),
            ],
        )
    }),
    ("18-help-join-failures", |app| {
        help(
            app,
            vec![
                (Check::Controller, Status::Failed(Failure::NoController)),
                (Check::PadsRead, Status::Failed(Failure::PadsUnreadable)),
                (Check::Decoder, Status::Failed(Failure::Decoder)),
                (Check::Capture, Status::Failed(Failure::Capture)),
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
                (Check::VirtualPads, Status::Failed(Failure::VirtualPads)),
                (Check::Decoder, Status::Failed(Failure::Decoder)),
            ],
        );
    }),
    ("18-help-marked", |app| {
        home(app);
        results(
            app,
            vec![
                (Check::RemoteControl, Status::Failed(Failure::NotAllowed)),
                (Check::Encoder, Status::Failed(Failure::Encoder)),
            ],
        );
        app.update(Message::Readiness(Msg::Open(Section::Share)));
    }),
    ("18-help-copied", |app| {
        help(app, Vec::new());
        app.update(Message::Readiness(Msg::CopyReport));
    }),
];
