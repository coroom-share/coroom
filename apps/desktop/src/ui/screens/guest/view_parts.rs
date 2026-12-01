use super::*;
use iced_widget::column;

pub(super) fn sound_menu<'a>(state: &State) -> Element<'a, Message> {
    let percent = state.game_volume;
    let muted = state.stats.as_ref().is_some_and(|s| s.game_muted);
    container(
        column![
            panel_heading(t!("room-volume-game"), None),
            ui::slider_with(
                0..=MAX_VOICE_VOLUME,
                percent,
                5,
                DEFAULT_VOICE_VOLUME,
                Some(mute_button(muted, on(Msg::ToggleGame))),
                t!("room-volume-percent", percent = percent),
                SliderClass::Overlay.muted(muted),
                |value| on(Msg::GameVolume(value)),
                Some(on(Msg::GameVolumeDone)),
            ),
            overlay_text(t!("room-sound-game-note"))
                .size(type_size::CAPTION)
                .wrapping(Wrapping::WordOrGlyph),
        ]
        .spacing(space::XS),
    )
    .padding(Padding::from([space::S, space::M]))
    .width(Length::Fixed(SOUND_MENU))
    .class(ContainerClass::Overlay)
    .into()
}

pub(super) fn mute_button<'a>(muted: bool, message: Message) -> Element<'a, Message> {
    bar_switch(
        if muted { Icon::VolumeOff } else { Icon::Volume },
        if muted {
            t!("room-unmute-sound")
        } else {
            t!("room-mute")
        },
        muted,
        false,
        message,
    )
}

pub(super) fn panel_heading<'a>(
    title: &str,
    right: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut line = row![
        text(title.to_owned())
            .size(type_size::SECONDARY)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Overlay)
            .width(Length::Fill)
            .wrapping(Wrapping::WordOrGlyph)
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    if let Some(right) = right {
        line = line.push(right);
    }
    line.into()
}

pub(super) fn stat_row<'a>(
    label: impl text::IntoFragment<'a>,
    value: String,
    widest: &[&str],
) -> Element<'a, Message> {
    row![
        overlay_text(label).width(Length::Fill),
        ui::figure(
            |content: String| {
                text(content)
                    .size(type_size::SECONDARY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Overlay)
            },
            value,
            widest,
        )
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center)
    .into()
}

pub(super) fn stat_section<'a>(
    title: &str,
    rows: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut content = column![panel_heading(title, None)].spacing(6);
    for row in rows {
        content = content.push(row);
    }
    content.into()
}
