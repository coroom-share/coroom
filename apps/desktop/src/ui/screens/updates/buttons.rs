use super::*;
use iced_widget::column;

pub(super) fn restart_button<'a>(app: &App, label: &'a str, kind: Kind) -> Element<'a, Message> {
    let can = app.update.updater.can_restart();
    let button = ui::button_with(
        kind,
        label,
        Some(Icon::RotateCcw),
        can.then(|| on(Msg::Restart)),
    );
    if can {
        button.into()
    } else {
        ui::with_tooltip(button, t!("update-closes-room"))
    }
}

pub(super) fn news_button<'a>(app: &App) -> Element<'a, Message> {
    ui::button_with(
        Kind::Flat,
        t!("update-whats-new"),
        Some(Icon::ExternalLink),
        Some(Message::OpenUrl(release_url(app))),
    )
    .into()
}

pub(super) fn see_button<'a>(app: &App, kind: Kind) -> Element<'a, Message> {
    ui::button_with(
        kind,
        t!("settings-see-version-new"),
        Some(Icon::ExternalLink),
        Some(Message::OpenUrl(release_url(app))),
    )
    .into()
}

pub(super) fn folder_button<'a>(folder: &str) -> Element<'a, Message> {
    ui::button_with(
        Kind::Flat,
        t!("update-open-folder"),
        Some(Icon::ExternalLink),
        Some(on(Msg::OpenFolder(folder.to_owned()))),
    )
    .into()
}

pub(super) fn notice<'a>(
    tone: Tone,
    glyph: Icon,
    title: String,
    body: String,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let svg = match tone {
        Tone::Neutral | Tone::Info => SvgClass::Accent,
        tone => SvgClass::Tone(tone),
    };
    let line = row![
        icon_with(glyph, 20.0, svg),
        column![
            ui::strong(title).wrapping(Wrapping::WordOrGlyph),
            ui::secondary(body).wrapping(Wrapping::WordOrGlyph),
        ]
        .spacing(2)
        .width(Length::Fill),
        Row::with_children(actions)
            .spacing(space::XS)
            .align_y(Alignment::Center),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    container(line)
        .padding(Padding::from([12.0, 14.0]))
        .width(Length::Fill)
        .class(ContainerClass::Banner(tone))
        .into()
}
