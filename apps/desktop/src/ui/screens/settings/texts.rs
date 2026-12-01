use super::*;
use iced_widget::column;

pub(super) fn help<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    container(ui::secondary(content).wrapping(Wrapping::WordOrGlyph))
        .max_width(HELP_WIDTH)
        .into()
}

pub(super) fn help_error<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    container(
        ui::secondary(content)
            .class(TextClass::Tone(Tone::Error))
            .wrapping(Wrapping::WordOrGlyph),
    )
    .max_width(HELP_WIDTH)
    .into()
}

pub(super) fn note<'a>(content: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    container(ui::caption(content).wrapping(Wrapping::WordOrGlyph))
        .max_width(HELP_WIDTH)
        .into()
}

pub(super) fn varying<'a>(
    variants: Vec<String>,
    current: Element<'a, Message>,
) -> Element<'a, Message> {
    ui::reserve(variants.into_iter().map(help), Some(current))
        .align_y(Vertical::Top)
        .into()
}

pub(super) fn steady<'a>(
    variants: Vec<Element<'a, Message>>,
    current: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    ui::reserve(variants, Some(current.into()))
        .align_x(Horizontal::Right)
        .into()
}

pub(super) fn copy_row<'a>(
    title: &'a str,
    subtitle: &'a str,
    value: &'a str,
) -> Element<'a, Message> {
    setting(
        title,
        Some(
            column![
                help(subtitle),
                ui::mono(login::grouped_fingerprint(value), type_size::SECONDARY)
                    .wrapping(Wrapping::WordOrGlyph),
            ]
            .spacing(space::XXS)
            .into(),
        ),
        None,
        ui::button_with(
            Kind::Normal,
            t!("settings-copy"),
            Some(Icon::Copy),
            Some(Message::Copy(value.to_owned())),
        ),
    )
}

pub fn ago_secs(seconds: u64) -> String {
    match seconds {
        0..60 => t!("settings-now-same").to_owned(),
        60..3600 => t!("settings-ago-min", valor = seconds / 60),
        3600..86_400 => t!("settings-ago-h", valor = seconds / 3600),
        _ => match seconds / 86_400 {
            1 => t!("settings-yesterday").to_owned(),
            days => t!("settings-ago-days", days = days),
        },
    }
}
