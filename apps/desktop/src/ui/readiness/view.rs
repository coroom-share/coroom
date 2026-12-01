use coroom_ui::Element;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::style::{ContainerClass, SvgClass, TextClass};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::{space, text as type_size};
use coroom_ui::widget::{self as ui, Kind};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{column, container, row, text};

use super::{Action, Check, Failure, Msg, Section, State, Status, row_id};
use crate::ui::app::{App, Message};

fn on(msg: Msg) -> Message {
    Message::Readiness(msg)
}

pub fn label(check: Check) -> &'static str {
    match check {
        Check::RemoteControl => t!("readiness-remote-control"),
        Check::Capture => t!("readiness-capture"),
        Check::Encoder => t!("readiness-encoder"),
        Check::VirtualPads => t!("readiness-virtual-pads"),
        Check::ShareAudio | Check::JoinAudio => t!("readiness-audio"),
        Check::Controller => t!("readiness-controller"),
        Check::PadsRead => t!("readiness-pads-read"),
        Check::Decoder => t!("readiness-decoder"),
    }
}

pub fn failure_text(failure: Failure) -> &'static str {
    match failure {
        Failure::NotAllowed => t!("readiness-failed-remote-control"),
        Failure::Capture => t!("readiness-failed-capture"),
        Failure::Encoder => t!("readiness-failed-encoder"),
        Failure::VirtualPads => t!("readiness-failed-virtual-pads"),
        Failure::Headphones => t!("readiness-failed-headphones"),
        Failure::Microphone => t!("readiness-failed-microphone"),
        Failure::NoController => t!("readiness-failed-controller"),
        Failure::PadsUnreadable => t!("readiness-failed-pads-read"),
        Failure::Decoder => t!("readiness-failed-decoder"),
    }
}

fn action_button<'a>(action: Action) -> Element<'a, Message> {
    let (label, icon) = match action {
        Action::Allow => (t!("readiness-allow"), Icon::Shield),
        Action::ChooseAudio => (t!("readiness-choose"), Icon::ChevronDown),
    };
    ui::button_with(Kind::Normal, label, Some(icon), Some(on(Msg::Act(action)))).into()
}

fn outcome<'a>(status: &Status) -> (Tone, Element<'a, Message>) {
    match status {
        Status::Running => (
            Tone::Neutral,
            icon_with(Icon::LoaderCircle, 16.0, SvgClass::Tone(Tone::Info)),
        ),
        Status::Ready(detail) => {
            let mut line = row![
                text(t!("readiness-ready"))
                    .size(type_size::BODY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Tone(Tone::Success))
            ]
            .align_y(Alignment::Center);
            if let Some(detail) = detail {
                line = line.push(ui::secondary(format!(" · {detail}")));
            }
            (Tone::Success, line.into())
        }
        Status::Failed(failure) => {
            let mut line = row![
                text(failure_text(*failure))
                    .size(type_size::BODY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Tone(Tone::Error))
                    .wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(space::S)
            .align_y(Alignment::Center);
            if let Some(action) = failure.action() {
                line = line.push(action_button(action));
            }
            (Tone::Error, line.into())
        }
    }
}

fn check_row<'a>(state: &State, check: Check) -> Element<'a, Message> {
    let (tone, trailing) = outcome(&state.status(check));
    let line = row![
        ui::dot(tone),
        ui::body(label(check)).width(Length::Fill),
        trailing
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
    .padding(Padding::from([10.0, space::M]));
    let mut row = container(line).id(row_id(check));
    if state.marked == Some(check) {
        row = row.class(ContainerClass::Banner(Tone::Warning));
    }
    row.into()
}

fn section<'a>(state: &State, which: Section) -> Element<'a, Message> {
    let (title, description) = match which {
        Section::Share => (t!("readiness-share"), t!("readiness-share-text")),
        Section::Join => (t!("readiness-join"), t!("readiness-join-text")),
    };
    let rows = which
        .checks()
        .iter()
        .map(|check| check_row(state, *check))
        .collect();
    ui::section(title, Some(description.to_owned()), rows)
}

fn logs<'a>(app: &App) -> Element<'a, Message> {
    let copy = if app.readiness.copied(app.now) {
        ui::button_with(
            Kind::Normal,
            t!("readiness-copied"),
            Some(Icon::Check),
            None,
        )
    } else {
        ui::button_with(
            Kind::Normal,
            t!("readiness-copy-report"),
            Some(Icon::Copy),
            Some(on(Msg::CopyReport)),
        )
    };
    let folder = ui::button_with(
        Kind::Normal,
        t!("readiness-open-log-folder"),
        Some(Icon::HardDrive),
        Some(on(Msg::OpenLogFolder)),
    );
    ui::section(
        t!("readiness-logs"),
        None,
        vec![
            ui::pref_row(
                t!("readiness-report"),
                Some(t!("readiness-report-text").to_owned()),
                copy,
            ),
            ui::pref_row(t!("readiness-log-folder"), None, folder),
        ],
    )
}

pub fn page(app: &App) -> Element<'_, Message> {
    let again = ui::button_with(
        Kind::Normal,
        t!("readiness-check-again"),
        Some(Icon::Refresh),
        Some(on(Msg::CheckAgain)),
    );
    let top = row![ui::fill(), again];
    column![
        top,
        section(&app.readiness, Section::Share),
        section(&app.readiness, Section::Join),
        logs(app),
    ]
    .spacing(space::L)
    .into()
}

pub fn pending_line<'a>(section: Section) -> Element<'a, Message> {
    let link = ui::button_with(
        Kind::Link,
        t!("readiness-open"),
        None,
        Some(on(Msg::Open(section))),
    );
    let note = row![
        ui::dot(Tone::Warning),
        text(t!("readiness-pending"))
            .size(type_size::SECONDARY)
            .class(TextClass::Tone(Tone::Warning)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    row![note, link]
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .wrap()
        .into()
}
