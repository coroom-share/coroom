use super::*;
use iced_widget::column;

pub(super) fn picker_view<'a>(app: &'a App, state: &'a State) -> Option<Element<'a, Message>> {
    if !picker_visible(app, state) {
        return None;
    }
    let slot = state.stats.as_ref()?.allowed.gamepad_slot?;
    let pads = state.pads.as_ref()?;
    let picked = picker_choice(app, state);
    let host = state
        .host_name
        .clone()
        .unwrap_or_else(|| t!("room-the-host").to_owned());
    let sending = pads.iter().any(|pad| pad.active);
    let title = if sending {
        t!("room-picker-change-title").to_owned()
    } else {
        t!("room-picker-you-gave", host = host.as_str())
    };
    let head = row![
        icon_with(Icon::Gamepad, 18.0, SvgClass::Overlay),
        column![
            text(title)
                .size(type_size::BODY)
                .font(coroom_ui::font::SEMIBOLD)
                .class(TextClass::Overlay)
                .wrapping(Wrapping::WordOrGlyph),
            overlay_text(t!("room-picker-choose", slot = slot))
                .size(type_size::CAPTION)
                .wrapping(Wrapping::WordOrGlyph),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    let mut list = Column::new().spacing(space::XXS);
    for pad in pads {
        let how = if pad.looks == PadLooks::NotAPad {
            t!("room-picker-not-looks").to_owned()
        } else {
            match pad.kind {
                PadKind::Hid | PadKind::XInput => {
                    t!("room-picker-as-is-which", host = host.as_str())
                }
                PadKind::Converted(_) => t!("room-picker-converted").to_owned(),
            }
        };
        let chosen = picked.as_ref() == Some(&pad.key);
        let label = column![
            text(ui::ellipsize(&pad.key.name, 40).into_owned())
                .size(type_size::SECONDARY)
                .font(if chosen {
                    coroom_ui::font::SEMIBOLD
                } else {
                    coroom_ui::font::UI
                })
                .wrapping(Wrapping::None),
            text(how)
                .size(type_size::CAPTION)
                .class(if chosen {
                    TextClass::Inherit
                } else {
                    TextClass::OverlaySecondary
                })
                .wrapping(Wrapping::WordOrGlyph),
        ]
        .spacing(2)
        .width(Length::Fill);
        list = list.push(
            button(label)
                .width(Length::Fill)
                .padding(Padding::from([space::XS, space::S]))
                .class(ButtonClass::OverlayChoice {
                    selected: chosen,
                    rule: 2.0,
                })
                .on_press(on(Msg::PickPad(pad.key.clone()))),
        );
    }
    let actions = row![
        ui::primary(t!("room-picker-send"), Some(on(Msg::SendPickedPad))),
        button(
            text(t!("room-picker-not-now"))
                .size(type_size::BODY)
                .font(coroom_ui::font::SEMIBOLD)
                .class(TextClass::Overlay)
        )
        .padding(Padding::from([space::XS, space::M]))
        .class(ButtonClass::Overlay { active: false })
        .on_press(on(Msg::ClosePadPicker)),
    ]
    .spacing(space::XS);
    Some(
        container(
            column![
                head,
                list,
                overlay_text(t!("room-picker-press"))
                    .size(type_size::CAPTION)
                    .wrapping(Wrapping::WordOrGlyph),
                actions,
            ]
            .spacing(space::S),
        )
        .padding(space::M)
        .width(Length::Fixed(PICKER_WIDTH))
        .class(ContainerClass::Overlay)
        .into(),
    )
}
