use super::*;
use iced_widget::{column, row};

pub(super) fn live_amount(app: &App) -> f32 {
    let motion = &app.host.motion;
    if held(app) {
        return 0.0;
    }
    if motion.live_since.is_some() {
        return 1.0;
    }
    let Some(ended) = motion.live_ended else {
        return 0.0;
    };
    let duration = app.motion().duration(Token::Screen);
    if duration.is_zero() {
        return 0.0;
    }
    let t = app.now.saturating_duration_since(ended).as_secs_f32() / duration.as_secs_f32();
    1.0 - EXIT_EASING.value(t.clamp(0.0, 1.0))
}

pub(super) fn live_glow(app: &App) -> f32 {
    app.host.motion.glow_at.map_or(0.0, |at| {
        1.0 - progress(app, at, Token::Moment, Duration::ZERO)
    })
}

pub(super) fn live_tag<'a>(seconds: u64, glow: f32) -> Element<'a, Message> {
    let line = |elapsed: String| -> Element<'a, Message> {
        row![
            ui::badge_text(t!("host-live").to_owned()).wrapping(Wrapping::None),
            ui::badge_text("·".to_owned()).wrapping(Wrapping::None),
            ui::badge_text(elapsed).wrapping(Wrapping::None),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
    };
    container(ui::steady(
        [line(stats::elapsed_widest(seconds).to_owned())],
        line(stats::elapsed(seconds)),
    ))
    .padding(Padding::from([3.0, 10.0]))
    .class(ContainerClass::LiveTag { glow })
    .into()
}

pub(crate) fn live_pill<'a>(app: &App) -> Option<Element<'a, Message>> {
    let since = app.host.motion.live_since?;
    let seconds = app.now.saturating_duration_since(since).as_secs();
    Some(live_tag(seconds, live_glow(app)))
}

pub(super) const PREVIEW_FRAME: f32 = 5.0;

pub(super) fn grown_preview<'a>(app: &App, content: Element<'a, Message>) -> Element<'a, Message> {
    let height = (PREVIEW_WIDTH * 9.0 / 16.0).round();
    let grown = app
        .host
        .motion
        .opened_at
        .map_or(1.0, |at| progress(app, at, Token::Moment, Duration::ZERO));
    let from = app.motion().start_scale(THUMB_WIDTH / PREVIEW_WIDTH);
    let scale = from + (1.0 - from) * grown;
    let rise = app.motion().slide(space::M) * (1.0 - grown);
    container(
        container(Shift::new(
            thumb(content, (PREVIEW_WIDTH * scale).round()),
            Vector::new(0.0, rise),
        ))
        .center_x(Length::Fixed(PREVIEW_WIDTH))
        .center_y(Length::Fixed(height)),
    )
    .padding(PREVIEW_FRAME)
    .class(ContainerClass::CardLive {
        live: live_amount(app),
        glow: live_glow(app),
    })
    .into()
}

pub(super) fn source_picker(app: &App) -> Element<'_, Message> {
    let state = &app.host;
    let chars = if compact(app) {
        TARGET_LABEL_CHARS_ROOM_COMPACT
    } else {
        TARGET_LABEL_CHARS_ROOM
    };
    let busy = state.picking || state.switching.is_some();
    let head = row![ui::strong(t!("host-share")), ui::fill(), mode_picker(state)]
        .spacing(space::S)
        .align_y(Alignment::Center);
    let mut help = column![ui::caption(state.mode.help()).wrapping(Wrapping::WordOrGlyph)];
    if state.source() == SourceChoice::App {
        help = help.push(ui::caption(t!("host-window-in-black")).wrapping(Wrapping::WordOrGlyph));
    }
    help = help.push(ui::caption(t!("host-change-last-picture")).wrapping(Wrapping::WordOrGlyph));
    let actions = row![
        ui::fill(),
        ui::button_with(
            Kind::Normal,
            t!("app-cancel"),
            None,
            (state.changing_source && state.switching.is_none())
                .then(|| on(Msg::ChangeSource(false))),
        ),
        ui::button_with(
            Kind::Primary,
            t!("host-share-this"),
            None,
            (state.changing_source && !busy && state.source_changed())
                .then(|| on(Msg::ApplySource)),
        ),
    ]
    .spacing(space::S)
    .align_y(Alignment::Center);
    column![head, target_control(state, chars), help.spacing(2), actions]
        .spacing(space::S)
        .into()
}
