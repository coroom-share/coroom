use super::*;

pub(super) fn talking_view<'a>(
    app: &'a App,
    state: &'a State,
    motion: Motion,
) -> Option<Element<'a, Message>> {
    use coroom_ui::avatar::{SPEAKER_AVATAR, SPEAKER_NAME_MAX, SPEAKERS_MAX_ROWS, ringed};
    let people = talking_members(state);
    if people.is_empty() {
        return None;
    }
    let (shown, rest) = coroom_ui::avatar::speaker_rows(people.len(), SPEAKERS_MAX_ROWS);
    let line = |leading: Element<'a, Message>, label: String| -> Element<'a, Message> {
        container(
            row![
                leading,
                text(label)
                    .size(type_size::SECONDARY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Overlay)
                    .wrapping(Wrapping::None),
            ]
            .spacing(space::XS)
            .align_y(Alignment::Center),
        )
        .padding(Padding {
            top: space::XXS,
            right: space::S,
            bottom: space::XXS,
            left: space::XXS,
        })
        .class(ContainerClass::Overlay)
        .into()
    };
    let mut column = Column::new().spacing(space::XXS);
    for member in &people[..shown] {
        let ring = ringed(
            &app.theme,
            &member.name,
            avatars::of(app, member.avatar),
            SPEAKER_AVATAR,
            true,
        );
        let entered = state
            .talk_since
            .get(&member.guest)
            .map_or(1.0, |at| entered(motion, Token::Panel, *at, app.now));
        column = column.push(Shift::new(
            line(
                ring,
                ui::ellipsize(&member.name, SPEAKER_NAME_MAX).into_owned(),
            ),
            Vector::new(-SPEAKER_SLIDE * (1.0 - entered), 0.0),
        ));
    }
    if rest > 0 {
        let count = container(
            text(format!("+{rest}"))
                .size(type_size::CAPTION)
                .font(coroom_ui::font::SEMIBOLD)
                .class(TextClass::Overlay),
        )
        .center_x(Length::Fixed(
            SPEAKER_AVATAR + 2.0 * coroom_ui::avatar::RING_PADDING,
        ))
        .center_y(Length::Fixed(
            SPEAKER_AVATAR + 2.0 * coroom_ui::avatar::RING_PADDING,
        ));
        column = column.push(line(count.into(), t!("room-speaking-more", n = rest)));
    }
    Some(column.into())
}
