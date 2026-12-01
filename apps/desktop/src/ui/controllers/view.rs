use coroom_ui::Element;
use coroom_ui::icon::{Icon, icon_with};
use coroom_ui::style::SvgClass;
use coroom_ui::theme::Tone;
use coroom_ui::widget as ui;
use iced_core::{Length, Padding};
use iced_widget::{Column, column, container};

use super::Msg;
use super::describe::{Line, Seen, describe};
use crate::ui::app::{App, Message};

fn on(msg: Msg) -> Message {
    Message::Controllers(msg)
}

pub fn section(app: &App) -> Element<'_, Message> {
    let detect = ui::normal(t!("controllers-detect-again"), Some(on(Msg::DetectAgain))).into();
    let padded = |content: Element<'static, Message>| -> Element<'static, Message> {
        container(content)
            .padding(Padding::from([12.0, 16.0]))
            .width(Length::Fill)
            .into()
    };
    let rows = match describe(app.controllers.as_ref(), &app.settings.input.pad, app.now) {
        Seen::Looking => vec![padded(ui::secondary(t!("controllers-looking")).into())],
        Seen::Unreadable => vec![padded(ui::banner(
            Tone::Error,
            t!("controllers-unreadable"),
            None,
        ))],
        Seen::Nothing => vec![padded(nothing_seen())],
        Seen::Pads(lines) => lines.into_iter().map(row).collect(),
    };
    ui::section_with(
        t!("controllers-title"),
        Some(t!("controllers-title-help").to_owned()),
        Some(detect),
        rows,
    )
}

fn nothing_seen<'a>() -> Element<'a, Message> {
    let reasons = [
        t!("controllers-reason-busy"),
        t!("controllers-reason-bluetooth"),
        t!("controllers-reason-driver"),
    ];
    let list = reasons.into_iter().fold(
        Column::new()
            .spacing(4)
            .push(ui::secondary(t!("controllers-none-intro"))),
        |list, reason| list.push(ui::secondary(format!("• {reason}"))),
    );
    column![
        ui::banner(Tone::Warning, t!("controllers-none-title"), None),
        list
    ]
    .spacing(8)
    .into()
}

fn row<'a>(line: Line) -> Element<'a, Message> {
    let icon = match line.tone {
        Tone::Success => Icon::CircleCheck,
        Tone::Warning => Icon::Warning,
        Tone::Error => Icon::CircleAlert,
        _ => Icon::Gamepad,
    };
    let leading = icon_with(icon, 18.0, SvgClass::Tone(line.tone));
    let action = line
        .offer
        .map(|key| ui::normal(t!("controllers-use"), Some(on(Msg::Use(key)))).into());
    ui::list_row(
        Some(leading),
        line.name,
        Some(line.detail),
        action.into_iter().collect(),
    )
}
