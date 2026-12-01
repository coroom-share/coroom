use super::*;
use iced_widget::column;

pub(super) fn room_summary(state: &State) -> String {
    let count = state.members.len();
    if state.reconnecting.is_some() {
        return t!("room-in-room-reconnecting", count = count);
    }
    match state.path {
        Some(Path::Direct) => t!("room-in-room-direct", count = count),
        Some(Path::Relayed) => t!("room-in-room-relay", count = count),
        None => t!("room-in-room", count = count),
    }
}

pub(super) fn people_tab<'a>(app: &'a App, state: &'a State) -> Element<'a, Message> {
    let mut content = Column::new()
        .spacing(space::M)
        .padding(Padding::from([space::S, space::M]));
    let seats = seat_row(
        &app.theme,
        &room_seats(app, state, true),
        SeatRow::overlay().min(0),
    );
    if state.members.is_empty() {
        content =
            content.push(column![seats, overlay_text(t!("room-waiting-ready"))].spacing(space::XS));
        return scrollable(content).height(Length::Fill).into();
    }
    content = content.push(
        column![
            seats,
            overlay_text(room_summary(state))
                .size(type_size::CAPTION)
                .wrapping(Wrapping::WordOrGlyph)
        ]
        .spacing(space::XS),
    );
    if let Some(own) = state.members.iter().find(|member| member.you) {
        content = content.push(stat_section(
            t!("room-your-voice"),
            vec![person_view(app, state, own)],
        ));
    }
    let mut others: Vec<&RoomMember> = state.members.iter().filter(|m| !m.you).collect();
    others.sort_by_key(|member| member_order(member));
    if !others.is_empty() {
        let mut rows: Vec<Element<'a, Message>> = others
            .into_iter()
            .map(|member| person_view(app, state, member))
            .collect();
        rows.push(
            overlay_text(t!("room-only-in-your-computer"))
                .size(type_size::CAPTION)
                .wrapping(Wrapping::WordOrGlyph)
                .into(),
        );
        content = content.push(stat_section(t!("room-others"), rows));
    }
    scrollable(content).height(Length::Fill).into()
}

pub(super) fn own_pad_view<'a>(app: &'a App, state: &State) -> Option<Element<'a, Message>> {
    let status = pad_status(app, state, app.now)?;
    let (glyph, color) = match status.problem {
        Some(_) => (
            Icon::CircleAlert,
            Some(dark(app).tone(status.tone).text.color()),
        ),
        None => (Icon::Gamepad, None),
    };
    let class = color.map_or(SvgClass::Overlay, |_| SvgClass::OverlayTone(status.tone));
    let mut line = text(status.text)
        .size(type_size::CAPTION)
        .wrapping(Wrapping::WordOrGlyph)
        .width(Length::Fill);
    line = match color {
        Some(color) => line.class(TextClass::Custom(color)),
        None => line.class(TextClass::Overlay),
    };
    let pads = state.pads.as_deref().unwrap_or_default();
    let pick = Message::Guest(Msg::OpenPadPicker);
    let action = if matches!(
        status.problem,
        Some(PadProblem::NoPad | PadProblem::Unreadable)
    ) {
        Some((
            t!("room-controller-why"),
            Message::Controllers(crate::ui::controllers::Msg::Explain),
        ))
    } else if pads.iter().any(|pad| pad.active) {
        Some((t!("room-controller-change"), pick))
    } else if !pads.is_empty() && !picker_visible(app, state) {
        Some((t!("room-controller-pick"), pick))
    } else {
        None
    };
    let mut content = row![icon_with(glyph, 14.0, class), line]
        .spacing(space::XS)
        .align_y(Alignment::Center);
    if let Some((label, message)) = action {
        content = content.push(
            button(
                text(label)
                    .size(type_size::CAPTION)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Overlay)
                    .wrapping(Wrapping::None),
            )
            .padding(Padding::from([space::XXS, space::XS]))
            .class(ButtonClass::Overlay { active: false })
            .on_press(message),
        );
    }
    Some(content.into())
}
