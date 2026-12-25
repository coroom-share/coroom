use super::*;

const DISC: f32 = 48.0;

const GLYPH: f32 = 18.0;

const NOTE_GAP: f32 = 6.0;

pub(super) fn on(msg: PictureMsg) -> Message {
    Message::Chat(Msg::Picture(msg))
}

pub(super) fn disc<'a>(
    app: &App,
    progress: Option<f32>,
    glyph: Option<Icon>,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let glyph = glyph.map(|glyph| icon_with(glyph, GLYPH, SvgClass::Overlay));
    let content = stack![
        center(ui::slot(progress.map(ui::ring))),
        center(ui::slot(glyph)),
    ];
    let disc = button(content)
        .width(Length::Fixed(DISC))
        .height(Length::Fixed(DISC))
        .padding(0)
        .class(ButtonClass::OverlayDisc)
        .on_press_maybe(on_press);
    Night::over(disc, Some(app.dark))
}

pub(super) fn waiting<'a>(app: &App, seen: Option<&Seen>) -> Option<Element<'a, Message>> {
    match seen.map(|seen| (&seen.state, seen.expected))? {
        (ChatImageState::Waiting, false) => Some(disc(app, None, Some(Icon::Download), None)),
        (ChatImageState::Waiting, true) => Some(disc(app, Some(0.0), None, None)),
        (ChatImageState::Fetching { received, total }, _) => {
            Some(disc(app, Some(fraction(*received, *total)), None, None))
        }
        _ => None,
    }
}

pub(super) fn sentence<'a>(look: Look, reason: &'a str) -> Element<'a, Message> {
    row![
        icon_with(Icon::CircleAlert, 14.0, SvgClass::Tone(Tone::Error)),
        text(reason)
            .size(type_size::CAPTION)
            .class(match look.surface {
                Surface::Overlay => TextClass::Overlay,
                Surface::Window => TextClass::Tone(Tone::Error),
            })
            .wrapping(Wrapping::WordOrGlyph),
    ]
    .spacing(NOTE_GAP)
    .align_y(Alignment::Center)
    .into()
}

pub(super) fn problem<'a>(
    look: Look,
    reason: &'a str,
    actions: Vec<(&'a str, PictureMsg)>,
) -> Element<'a, Message> {
    let actions = actions.into_iter().map(|(label, msg)| {
        let label = text(label)
            .size(type_size::CAPTION)
            .font(coroom_ui::font::SEMIBOLD);
        button(label)
            .padding(Padding::from([6.0, 8.0]))
            .class(ButtonClass::Link)
            .on_press(on(msg))
            .into()
    });
    let together = iced_widget::Row::with_children(actions).spacing(NOTE_GAP);
    row![sentence(look, reason), together]
        .spacing(NOTE_GAP)
        .align_y(Alignment::Center)
        .wrap()
        .into()
}

pub(super) fn below(note: Option<Element<'_, Message>>) -> Element<'_, Message> {
    ui::slot(note.map(|note| {
        container(note)
            .padding(Padding {
                top: NOTE_GAP,
                ..Padding::ZERO
            })
            .into()
    }))
}

pub(super) fn trouble_note<'a>(
    look: Look,
    trouble: Trouble,
    id: ChatImageId,
) -> Element<'a, Message> {
    let retry = (t!("chat-image-retry"), PictureMsg::Fetch(id));
    match trouble {
        Trouble::Broken => sentence(look, t!("chat-image-error-load")),
        Trouble::NotLoaded => problem(look, t!("chat-image-error-load"), vec![retry]),
        Trouble::Gone => text(t!("chat-image-gone"))
            .size(type_size::CAPTION)
            .class(look.secondary())
            .into(),
    }
}
