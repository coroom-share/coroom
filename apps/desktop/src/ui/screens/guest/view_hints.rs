use super::*;
use iced_widget::column;

pub fn input_hint(app: &App, state: &State) -> Option<String> {
    let allowed = state
        .stats
        .as_ref()
        .is_some_and(|stats| stats.allowed.keyboard_mouse);
    if !allowed || state.voice_only() {
        return None;
    }
    Some(if state.forwarding {
        t!(
            "room-release-keyboard-and-mouse",
            key = app.settings.input.shortcuts.release
        )
    } else {
        t!("room-click-for-use-keyboard-and-mouse").to_owned()
    })
}

pub fn pad_hint(app: &App, state: &State) -> Option<String> {
    let slot = state.stats.as_ref()?.allowed.gamepad_slot?;
    let problem = pad_status(app, state, app.now)?.problem?;
    Some(pad_problem_short(problem, slot))
}

pub(super) fn input_hint_view<'a>(app: &App, state: &State) -> Option<Element<'a, Message>> {
    let pad = pad_hint(app, state);
    let glyph = if pad.is_some() {
        Icon::Gamepad
    } else if state.forwarding {
        Icon::Keyboard
    } else {
        Icon::Mouse
    };
    let hint = match pad {
        Some(pad) => pad,
        None => input_hint(app, state)?,
    };
    let content = row![
        icon_with(glyph, 16.0, SvgClass::Overlay),
        text(hint)
            .size(type_size::SECONDARY)
            .class(TextClass::Overlay)
            .wrapping(Wrapping::None),
    ]
    .spacing(space::XS)
    .align_y(Alignment::Center);
    Some(
        container(content)
            .padding(Padding::from([0.0, 12.0]))
            .height(Length::Fixed(PILL_HEIGHT))
            .center_y(Length::Fixed(PILL_HEIGHT))
            .class(ContainerClass::OverlayPill)
            .into(),
    )
}

pub fn notice_text(app: &App, notice: Notice) -> (String, Option<String>) {
    let keys = &app.settings.input.shortcuts;
    match notice {
        Notice::Immersive => (
            t!("room-notice-immersive").to_owned(),
            Some(t!(
                "room-notice-immersive-keys",
                desktop = keys.immersive,
                release = keys.release
            )),
        ),
        Notice::Taken => (
            t!("room-notice-taken").to_owned(),
            Some(t!("room-notice-taken-keys", release = keys.release)),
        ),
        Notice::Released => (t!("room-notice-you-released").to_owned(), None),
    }
}

pub(super) fn notice_view<'a>(app: &App, notice: Notice) -> Element<'a, Message> {
    let glyph = match notice {
        Notice::Immersive => Icon::Pointer,
        Notice::Taken => Icon::Keyboard,
        Notice::Released => Icon::Mouse,
    };
    let (title, keys) = notice_text(app, notice);
    let mut texts = column![
        text(title)
            .size(type_size::HEADING)
            .font(coroom_ui::font::SEMIBOLD)
            .class(TextClass::Overlay)
            .wrapping(Wrapping::None)
    ]
    .spacing(2);
    if let Some(keys) = keys {
        texts = texts.push(
            text(keys)
                .size(type_size::BODY)
                .class(TextClass::OverlaySecondary)
                .wrapping(Wrapping::None),
        );
    }
    container(
        row![icon_with(glyph, 24.0, SvgClass::Overlay), texts]
            .spacing(space::S)
            .align_y(Alignment::Center),
    )
    .padding(Padding::from([0.0, space::L]))
    .height(Length::Fixed(NOTICE_HEIGHT))
    .center_y(Length::Fixed(NOTICE_HEIGHT))
    .class(ContainerClass::Overlay)
    .into()
}
