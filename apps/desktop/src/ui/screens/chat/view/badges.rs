use super::*;
use iced_widget::column;

const NOTICE_WIDEST: f32 = 360.0;

const NOTICE_PADDING: Padding = Padding {
    top: 8.0,
    right: 12.0,
    bottom: 8.0,
    left: 10.0,
};

const WORDS: f32 =
    NOTICE_WIDEST - NOTICE_PADDING.left - NOTICE_PADDING.right - AUTHOR_SEAT - space::XS;

pub fn with_unread<'a>(
    control: impl Into<Element<'a, Message>>,
    unread: usize,
    side: f32,
) -> Element<'a, Message> {
    let control = control.into();
    if unread == 0 {
        return stack![control, ui::slot(None)].into();
    }
    let label = if unread > 99 {
        "99+".to_owned()
    } else {
        unread.to_string()
    };
    let single = label.chars().count() == 1;
    const SIZE: f32 = 10.5;
    let badge = container(ui::cap_centered(
        text(label)
            .size(SIZE)
            .font(coroom_ui::font::SEMIBOLD)
            .line_height(iced_core::text::LineHeight::Absolute(iced_core::Pixels(
                14.0,
            )))
            .wrapping(Wrapping::None),
        SIZE,
    ))
    .padding(Padding::from([0.0, if single { 0.0 } else { 4.0 }]))
    .center_x(if single {
        Length::Fixed(16.0)
    } else {
        Length::Shrink
    })
    .center_y(Length::Fixed(16.0))
    .class(ContainerClass::Counter);
    stack![
        control,
        container(badge)
            .width(Length::Fixed(side))
            .align_x(iced_core::alignment::Horizontal::Right),
    ]
    .into()
}

pub fn bubbles(app: &App) -> Option<Element<'_, Message>> {
    let chat = &app.chat;
    if chat.bubbles.is_empty() || visible(app) {
        return None;
    }
    let skip = chat.bubbles.len().saturating_sub(BUBBLES_SHOWN);
    let mut list = Column::new()
        .spacing(space::XS)
        .align_x(iced_core::alignment::Horizontal::Right);
    if skip > 0 {
        list = list.push(
            container(
                text(t!("chat-and-n-more", count = skip))
                    .size(type_size::CAPTION)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Overlay),
            )
            .padding(Padding::from([4.0, 12.0]))
            .class(ContainerClass::OverlayPill),
        );
    }
    for bubble in &chat.bubbles[skip..] {
        let picture = bubble.line.image.as_ref();
        let beside = picture.map_or(0.0, |_| NOTICE + space::XS);
        let name = author_name(&bubble.line, None);
        let mut who = row![
            text(name.clone())
                .size(type_size::SECONDARY)
                .font(coroom_ui::font::SEMIBOLD)
                .class(TextClass::Overlay)
        ]
        .spacing(space::XS)
        .align_y(Alignment::Center);
        if bubble.line.author.guest == 0 {
            who = who.push(
                text(t!("chat-host"))
                    .size(type_size::CAPTION)
                    .class(TextClass::OverlaySecondary),
            );
        }
        let summary = summary(&bubble.line, usize::MAX);
        let first_line = summary.lines().next().unwrap_or_default();
        let body = text(ui::ellipsize(first_line, 44).into_owned())
            .size(type_size::SECONDARY)
            .class(TextClass::OverlaySecondary)
            .wrapping(Wrapping::WordOrGlyph);
        list = list.push(
            mouse_area(
                container(
                    row![
                        avatars::view(
                            app,
                            &name,
                            avatars::of_member(app, bubble.line.author.guest, bubble.line.own),
                            AUTHOR_SEAT,
                        ),
                        column![who, body].spacing(2).max_width(WORDS - beside)
                    ]
                    .push(picture.map(|picture| notice_thumb(app, picture)))
                    .spacing(space::XS)
                    .align_y(Alignment::Center),
                )
                .padding(NOTICE_PADDING)
                .max_width(NOTICE_WIDEST)
                .class(ContainerClass::Overlay),
            )
            .interaction(mouse::Interaction::Pointer)
            .on_press(Message::Chat(Msg::Open)),
        );
    }
    Some(list.into())
}
