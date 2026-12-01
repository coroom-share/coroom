use coroom_ui::Element;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::style::{ButtonClass, ContainerClass, SvgClass, TextClass};
use coroom_ui::theme::Tone;
use coroom_ui::tokens::{space, text as type_size};
use coroom_ui::widget::{self as ui, Kind};
use iced_core::text::Wrapping;
use iced_core::{Alignment, Length, Padding};
use iced_widget::{column, container, row, text};

use coroom_session::input::gamepad::PadChoice;
use coroom_session::readiness::{Check, CheckState, Fix, Side};

use super::{Msg, failure_text, label, row_id};
use crate::ui::app::{App, Message};

fn on(msg: Msg) -> Message {
    Message::Readiness(msg)
}

fn action_button<'a>(fix: Fix) -> Element<'a, Message> {
    let (label, icon) = match fix {
        Fix::Allow => (t!("readiness-allow"), Icon::Shield),
        Fix::ChooseDevice | Fix::ChooseController => (t!("readiness-choose"), Icon::ChevronRight),
    };
    ui::button_with(Kind::Normal, label, Some(icon), Some(on(Msg::Act(fix)))).into()
}

fn outcome<'a>(status: &CheckState, detail: Option<String>) -> (Tone, Element<'a, Message>) {
    match status {
        CheckState::Checking => (
            Tone::Neutral,
            icon_with(Icon::LoaderCircle, 16.0, SvgClass::Tone(Tone::Info)),
        ),
        CheckState::Ready => {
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
        CheckState::Failed(failure) => {
            let mut line = row![
                text(failure_text(failure))
                    .size(type_size::BODY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Tone(Tone::Error))
                    .wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(space::S)
            .align_y(Alignment::Center);
            if let Some(fix) = failure.fix() {
                line = line.push(action_button(fix));
            }
            (Tone::Error, line.into())
        }
    }
}

fn check_row<'a>(app: &App, check: Check) -> Element<'a, Message> {
    let state = &app.readiness;
    let detail = match (&app.settings.input.pad, check) {
        (PadChoice::Pad(key), Check::ControllerChosen) => Some(key.name.clone()),
        _ => None,
    };
    let (tone, trailing) = outcome(&state.status(check), detail);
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

fn section(app: &App, side: Side) -> Element<'_, Message> {
    let (title, description) = match side {
        Side::Host => (t!("readiness-share"), t!("readiness-share-text")),
        Side::Guest => (t!("readiness-join"), t!("readiness-join-text")),
    };
    let rows = Check::of(side)
        .iter()
        .map(|check| check_row(app, *check))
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
        section(app, Side::Host),
        section(app, Side::Guest),
        logs(app),
    ]
    .spacing(space::L)
    .into()
}

pub fn pending_line<'a>(side: Side) -> Element<'a, Message> {
    let link = iced_widget::button(
        text(t!("readiness-open"))
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::SEMIBOLD),
    )
    .padding(0)
    .class(ButtonClass::Link)
    .on_press(on(Msg::Open(side)));
    let note = row![
        ui::dot(Tone::Warning),
        text(t!("readiness-pending"))
            .size(type_size::SECONDARY)
            .class(TextClass::Tone(Tone::Warning)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    row![note, link]
        .spacing(6)
        .align_y(Alignment::Center)
        .wrap()
        .into()
}
