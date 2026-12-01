use super::*;
use iced_widget::column;

pub(super) const TICKET_WIDTH: f32 = 380.0;

pub(super) fn code_ticket<'a>(app: &App, room: &Room) -> Element<'a, Message> {
    let label = match &room.code {
        Some(_) => t!("host-code-room"),
        None => t!("host-creating-room"),
    };
    let body = column![
        ui::one_line(label, ui::caption).width(Length::Fill),
        code_sign(app, room.code.as_deref()),
    ]
    .spacing(space::XS);
    ui::ticket(body, copy_button(app, room))
}

pub(super) const CODE_LENGTH: usize = 6;

pub(super) fn code_sign<'a>(app: &App, code: Option<&str>) -> Element<'a, Message> {
    let motion = app.motion();
    let at = app.host.motion.code_at;
    let landed = |index: usize| {
        at.map_or(1.0, |at| {
            progress(app, at, Token::Panel, motion.stagger(index))
        })
    };
    let characters: Vec<char> = ui::code_groups(code.unwrap_or_default())
        .concat()
        .chars()
        .collect();
    if let Some(code) = code
        && (0..characters.len()).all(|index| landed(index) >= 1.0)
    {
        return ui::code_cells(code, CodeSize::Large);
    }
    let cell = CodeSize::Large.cell();
    let fall = motion.slide(space::S);
    let color = app.theme.palette.text;
    let count = characters.len().max(CODE_LENGTH);
    let cells = (0..count).map(|index| -> Element<'a, Message> {
        let glyph: Element<'a, Message> = match characters.get(index) {
            Some(character) => {
                let shown = landed(index);
                let glyph = iced_widget::text(character.to_string())
                    .size(cell.text)
                    .font(coroom_ui::font::SEMIBOLD)
                    .wrapping(Wrapping::None)
                    .class(TextClass::Custom(color.alpha(shown)));
                Shift::new(
                    ui::cap_centered(glyph, cell.text),
                    Vector::new(0.0, -fall * (1.0 - shown)),
                )
                .into()
            }
            None => iced_widget::Space::new().into(),
        };
        container(glyph)
            .center_x(Length::Fixed(cell.width))
            .center_y(Length::Fixed(cell.height))
            .class(ContainerClass::CodeCell {
                radius: cell.radius,
            })
            .into()
    });
    let cells: Vec<Element<'a, Message>> = cells.collect();
    let mut groups = Row::new()
        .spacing(cell.group_gap)
        .align_y(Alignment::Center);
    let mut cells = cells.into_iter().peekable();
    while cells.peek().is_some() {
        groups = groups.push(
            Row::with_children(cells.by_ref().take(coroom_ui::tokens::sign::GROUP))
                .spacing(cell.gap),
        );
    }
    groups.into()
}

pub(super) fn room_badge<'a>(app: &App, room: &Room, steady: bool) -> Element<'a, Message> {
    let badge = |variant: usize| -> Element<'a, Message> {
        match variant {
            0 if held(app) => ui::status_badge(Tone::Neutral, t!("host-streaming")),
            0 => ui::status_badge(Tone::Success, t!("host-streaming")),
            1 => ui::status_badge(Tone::Neutral, t!("host-mode-voice-only")),
            2 => ui::status_badge(Tone::Neutral, t!("host-waiting-guests")),
            3 => ui::status_badge(Tone::Warning, t!("host-choosing-codec")),
            _ => ui::status_badge(Tone::Neutral, t!("host-creating")),
        }
    };
    let current = if room.code.is_none() {
        4
    } else if voice_only(&app.host) {
        1
    } else {
        match (&room.codec, room.guests.is_empty()) {
            (Some(_), _) => 0,
            (None, true) => 2,
            (None, false) => 3,
        }
    };
    if steady {
        ui::reserve((0..5).map(badge), Some(badge(current))).into()
    } else {
        badge(current)
    }
}

pub(super) fn copy_button<'a>(app: &App, room: &Room) -> Element<'a, Message> {
    let copied_at = app
        .host
        .motion
        .copied_at
        .filter(|at| app.now.saturating_duration_since(*at) < COPIED);
    let (glyph, tint, tip) = match (copied_at, &room.code) {
        (Some(_), _) => (
            Icon::Check,
            SvgClass::Tone(Tone::Success),
            t!("app-copied-clipboard"),
        ),
        (None, Some(_)) => (Icon::Copy, SvgClass::Text, t!("host-copy-code")),
        (None, None) => (Icon::Copy, SvgClass::Secondary, t!("host-creating-room")),
    };
    let pulse = match copied_at {
        Some(at) if !app.motion().is_reduced() => {
            let t = progress(app, at, Token::Panel, Duration::ZERO);
            0.25 * (t * std::f32::consts::PI).sin()
        }
        _ => 0.0,
    };
    let control = coroom_ui::animate::button(iced_widget::center(icon_with(
        glyph,
        size::ICON * (1.0 + pulse),
        tint,
    )))
    .width(Length::Fixed(size::CONTROL))
    .height(Length::Fixed(size::CONTROL))
    .padding(0)
    .class(ButtonClass::Normal)
    .press_scale(true)
    .on_press_maybe(room.code.as_ref().map(|_| on(Msg::CopyCode)));
    ui::with_tooltip(control, tip)
}
