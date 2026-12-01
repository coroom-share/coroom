use super::*;

pub(super) fn median(samples: usize, p50_us: u64) -> String {
    if samples > 0 {
        format!("{} ms", stats::number(p50_us as f64 / 1000.0, 0))
    } else {
        t!("room-measuring").to_owned()
    }
}

pub(super) fn level_badge<'a>(level: QualityLevel) -> Element<'a, Message> {
    let badge = |level: QualityLevel| -> Element<'a, Message> {
        let tone = quality_tone(level);
        container(
            row![
                ui::dot(tone),
                text(quality_label(level))
                    .size(type_size::CAPTION)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Overlay)
                    .wrapping(Wrapping::None),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([3.0, 10.0]))
        .class(ContainerClass::OverlayBadge(tone))
        .into()
    };
    ui::reserve(LEVELS.map(&badge), Some(badge(level)))
        .align_x(Horizontal::Right)
        .into()
}

pub(super) fn safety_block<'a>(number: &str) -> Element<'a, Message> {
    let groups: Vec<&str> = number.split_whitespace().collect();
    let lines = groups.chunks(SAFETY_GROUPS_PER_LINE).map(|line| {
        text(line.join(" "))
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::MONO)
            .class(TextClass::Overlay)
            .wrapping(Wrapping::None)
            .into()
    });
    Column::with_children(lines).spacing(2).into()
}
