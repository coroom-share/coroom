use super::*;
use iced_widget::column;

pub(super) fn section_title<'a>(title: &'a str, detail: Option<String>) -> Element<'a, Message> {
    let mut line = row![ui::strong(title).size(SECTION_TITLE)]
        .spacing(gap::XS)
        .align_y(Alignment::Center);
    if let Some(detail) = detail {
        line = line.push(ui::caption(detail).wrapping(Wrapping::WordOrGlyph));
    }
    line.into()
}

pub(super) fn section<'a>(
    title: Element<'a, Message>,
    content: impl Into<Element<'a, Message>>,
) -> Column<'a, Message, coroom_ui::Theme> {
    column![title, content.into()].spacing(gap::XS)
}

pub(super) const SECTION_TITLE: f32 = 15.0;

pub(super) const ADDRESS_SIZE: f32 = 11.0;

pub(super) fn line_view<'a>(line: Line) -> Element<'a, Message> {
    let (svg, class) = match line.tone {
        Some(tone) => (SvgClass::Tone(tone), TextClass::Tone(tone)),
        None => (SvgClass::Secondary, TextClass::Secondary),
    };
    let mut texts = column![
        ui::body(line.title).wrapping(Wrapping::WordOrGlyph),
        ui::secondary(line.explanation).wrapping(Wrapping::WordOrGlyph),
    ]
    .spacing(2)
    .width(Length::Fill);
    if let Some(address) = line.address {
        texts = texts.push(
            ui::mono(address, ADDRESS_SIZE)
                .class(TextClass::Secondary)
                .wrapping(Wrapping::Glyph),
        );
    }
    container(
        row![
            icon_with(line.glyph, 18.0, svg),
            texts,
            ui::strong(line.result)
                .size(type_size::CAPTION)
                .class(class)
                .wrapping(Wrapping::None),
        ]
        .spacing(gap::S)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([10.0, 16.0]))
    .width(Length::Fill)
    .into()
}

pub(super) fn metric_view<'a>(metric: Metric) -> Element<'a, Message> {
    let mut texts = column![ui::body(metric.label).wrapping(Wrapping::WordOrGlyph)]
        .spacing(2)
        .width(Length::Fill);
    if let Some(detail) = metric.detail {
        texts = texts.push(ui::caption(detail).wrapping(Wrapping::WordOrGlyph));
    }
    let widest: Vec<&str> = metric.widest.iter().map(String::as_str).collect();
    let value: Element<'a, Message> = if metric.technical {
        ui::figure(
            |value: String| ui::mono(value, type_size::SECONDARY),
            metric.value,
            &widest,
        )
    } else {
        ui::figure(ui::strong, metric.value, &widest)
    };
    container(
        row![texts, value]
            .spacing(gap::M)
            .align_y(Alignment::Center),
    )
    .padding(Padding::from([10.0, 16.0]))
    .width(Length::Fill)
    .into()
}
