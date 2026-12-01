use super::*;
use iced_widget::{column, row};

pub(super) fn detail_row<'a>(
    title: impl iced_core::text::IntoFragment<'a>,
    help: impl iced_core::text::IntoFragment<'a>,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        column![
            ui::body(title),
            ui::caption(help).wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(2)
        .width(Length::Fill),
        control.into()
    ]
    .spacing(space::M)
    .align_y(Alignment::Center)
    .into()
}

pub(super) fn volume_slider<'a>(
    width: f32,
    percent: u8,
    muted: bool,
    (icon, muted_icon): (Icon, Icon),
    (speaker_tip, on_speaker): (String, Message),
    on_change: impl Fn(u8) -> Message + 'a,
    on_release: Message,
) -> Element<'a, Message> {
    let speaker = ui::icon_button(
        if muted { muted_icon } else { icon },
        speaker_tip,
        Some(on_speaker),
    );
    container(ui::slider_with(
        0..=MAX_VOICE_VOLUME,
        percent,
        5,
        DEFAULT_VOICE_VOLUME,
        Some(speaker),
        t!("host-volume-percent", percent = percent),
        SliderClass::Accent.muted(muted),
        on_change,
        Some(on_release),
    ))
    .width(Length::Fixed(width))
    .into()
}

pub(super) const VOLUME_WIDTH: f32 = 260.0;

pub(super) const VOLUME_WIDTH_COMPACT: f32 = 170.0;

pub(super) fn volume_width(app: &App) -> f32 {
    if compact(app) {
        VOLUME_WIDTH_COMPACT
    } else {
        VOLUME_WIDTH
    }
}
