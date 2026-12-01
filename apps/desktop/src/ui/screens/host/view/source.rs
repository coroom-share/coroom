use super::*;
use iced_widget::{column, row};

pub(super) fn target_control(state: &State, chars: usize) -> Element<'_, Message> {
    let window = state.source() == SourceChoice::App;
    let options = state.current_options();
    if state.mode == ShareMode::Nothing {
        return ui::body(t!("host-voice-only-detail"))
            .wrapping(Wrapping::WordOrGlyph)
            .into();
    }
    if state.mode == ShareMode::Test {
        return column![
            ui::body(t!("host-font-test-help")).wrapping(Wrapping::WordOrGlyph),
            ui::button_with(
                Kind::Link,
                t!("host-return-a-screen"),
                None,
                Some(on(Msg::Mode(ShareMode::Screen))),
            ),
        ]
        .spacing(space::XXS)
        .into();
    }
    if let Some(err) = options.and_then(|options| options.targets_error.as_ref())
        && options.is_some_and(|options| options.targets.is_empty())
    {
        return column![
            ui::strong(if window {
                t!("host-could-not-list-windows-title")
            } else {
                t!("host-could-not-list-monitors-title")
            }),
            ui::caption(err.as_str()).wrapping(Wrapping::WordOrGlyph),
        ]
        .spacing(2)
        .into();
    }
    let Some(options) = options else {
        return ui::secondary(t!("host-looking")).into();
    };
    if state.system_picks() {
        return picked_control(state);
    }
    let label = |target: &CaptureTarget| TargetLabel {
        target: target.clone(),
        chars,
    };
    select_fill(
        options.targets.iter().map(label).collect(),
        state.target.as_ref().map(label),
        |picked: TargetLabel| on(Msg::Target(TargetOption(picked.target))),
    )
}

pub(super) fn picked_control(state: &State) -> Element<'_, Message> {
    let window = state.source() == SourceChoice::App;
    let busy = state.picking || state.switching.is_some();
    let (text, subtitle) = match (&state.picked, state.picking) {
        (_, true) => (t!("host-choose-in-picker-system").to_owned(), None),
        (Some(picked), false) => (picked_label(&picked.target), None),
        (None, false) => (
            if window {
                t!("host-still-not-you-have-chosen-window")
            } else {
                t!("host-still-not-you-have-chosen-monitor")
            }
            .to_owned(),
            (!state.is_open()).then(|| t!("host-yes-not-you-choose-now")),
        ),
    };
    let action = match (&state.picked, window) {
        (None, _) => t!("host-choose"),
        (Some(_), false) => t!("host-change-points"),
        (Some(_), true) => t!("host-choose-another"),
    };
    let mut texts = column![ui::body(text).wrapping(Wrapping::WordOrGlyph)].spacing(2);
    if let Some(subtitle) = subtitle {
        texts = texts.push(ui::caption(subtitle).wrapping(Wrapping::WordOrGlyph));
    }
    column![
        texts,
        ui::button_with(Kind::Normal, action, None, (!busy).then(|| on(Msg::Pick))),
    ]
    .spacing(space::XS)
    .into()
}

pub(super) fn mode_picker(state: &State) -> Element<'_, Message> {
    ui::segmented(
        ShareMode::PICKER
            .iter()
            .map(|mode| {
                (
                    mode.label().to_owned(),
                    on(Msg::Mode(*mode)),
                    state.mode == *mode,
                )
            })
            .collect(),
    )
}

pub(super) fn source_card(app: &App, real: bool) -> Element<'_, Message> {
    let state = &app.host;
    let preview = thumb(
        placeholder(
            state.mode.icon(),
            if state.mode == ShareMode::Nothing {
                t!("host-voice-only-and-chat")
            } else {
                t!("host-view-preview-open")
            },
        ),
        THUMB_WIDTH,
    );
    let mut side = column![target_control(state, TARGET_LABEL_CHARS)].spacing(space::XS);
    if state.mode != ShareMode::Test {
        let mut help = column![ui::caption(state.mode.help()).wrapping(Wrapping::WordOrGlyph)];
        if state.source() == SourceChoice::App {
            help =
                help.push(ui::caption(t!("host-window-in-black")).wrapping(Wrapping::WordOrGlyph));
        }
        help = help.push(ui::caption(t!("host-can-change-inside")).wrapping(Wrapping::WordOrGlyph));
        side = side.push(help.spacing(2));
    }
    let body = row![preview, side.width(Length::Fill)]
        .spacing(space::M)
        .align_y(Alignment::Center);
    let class = if state.mode == ShareMode::Nothing {
        ContainerClass::Card
    } else {
        ContainerClass::CardAccent
    };
    let card = container(body)
        .padding(space::M)
        .width(Length::Fill)
        .height(if real { Length::Fill } else { Length::Shrink })
        .align_y(iced_core::alignment::Vertical::Center)
        .class(class);
    group(
        group_head(t!("host-share"), None, Some(mode_picker(state))),
        card,
    )
    .height(if real { Length::Fill } else { Length::Shrink })
    .into()
}
