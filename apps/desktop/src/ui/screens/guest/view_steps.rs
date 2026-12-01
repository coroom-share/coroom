use super::*;
use iced_widget::column;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    Done,
    Active,
    Pending,
}

pub(super) fn marks(state: &State) -> [Mark; 5] {
    let signal = if state.host_name.is_some() {
        Mark::Done
    } else {
        Mark::Active
    };
    let next = |done: bool, previous: Mark| match (done, previous) {
        (true, _) => Mark::Done,
        (false, Mark::Done) => Mark::Active,
        _ => Mark::Pending,
    };
    let keys = next(state.keys, signal);
    let link = next(state.path.is_some(), keys);
    let quality = next(state.estimate.is_some(), link);
    let video = next(state.feed.has_frame(), quality);
    [signal, keys, link, quality, video]
}

pub(super) fn spinner<'a>(app: &App, state: &State) -> Element<'a, Message> {
    let turn = if app.motion().is_off() {
        0.0
    } else {
        let elapsed = app
            .now
            .saturating_duration_since(state.started)
            .as_secs_f32();
        (elapsed / SPIN.as_secs_f32()).fract() * std::f32::consts::TAU
    };
    iced_widget::svg::Svg::<'a, coroom_ui::Theme>::new(Icon::LoaderCircle.handle())
        .width(Length::Fixed(20.0))
        .height(Length::Fixed(20.0))
        .rotation(iced_core::Rotation::Floating(iced_core::Radians(turn)))
        .class(SvgClass::Accent)
        .into()
}

pub(super) fn step<'a>(
    mark: Mark,
    title: &'a str,
    detail: Option<String>,
    spin: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let glyph: Element<'a, Message> = match (mark, spin) {
        (Mark::Done, _) => icon_with(Icon::CircleCheck, 20.0, SvgClass::Tone(Tone::Success)),
        (Mark::Active, Some(spin)) => spin,
        (Mark::Active, None) => icon_with(Icon::Hourglass, 20.0, SvgClass::Accent),
        (Mark::Pending, _) => icon_with(Icon::CircleDashed, 20.0, SvgClass::Secondary),
    };
    let mut texts = column![match mark {
        Mark::Active => ui::strong(title),
        Mark::Done => ui::body(title),
        Mark::Pending => ui::body(title).class(TextClass::Secondary),
    }]
    .spacing(2);
    if let Some(detail) = detail {
        texts = texts.push(ui::secondary(detail).wrapping(Wrapping::WordOrGlyph));
    }
    row![
        iced_widget::Space::new().height(Length::Fixed(STEP_MIN)),
        glyph,
        texts.width(Length::Fill)
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
    .padding(Padding::from([space::XXS, space::M]))
    .into()
}

pub(super) fn quality_card<'a>(estimate: &Estimate) -> Element<'a, Message> {
    let tone = quality_tone(estimate.level);
    let digits = format!("{:.0}", estimate.rtt_ms.max(0.0));
    let figure: Element<'a, Message> = if digits.len() <= ESTIMATE_DIGITS {
        ui::code_cells(&digits, CodeSize::Large)
    } else {
        text(digits)
            .size(type_size::DISPLAY)
            .font(coroom_ui::font::SEMIBOLD)
            .wrapping(Wrapping::None)
            .into()
    };
    ui::card(
        column![
            row![
                ui::strong(t!("room-quality-expected-with-this-host")).width(Length::Fill),
                ui::status_badge(tone, estimate.level.label()),
            ]
            .spacing(space::S)
            .align_y(Alignment::Center),
            row![
                figure,
                column![
                    ui::heading(t!("room-ms")),
                    ui::secondary(t!("room-one-way-and-back")).wrapping(Wrapping::WordOrGlyph)
                ]
                .spacing(2)
            ]
            .spacing(space::S)
            .align_y(Alignment::End),
            column![
                ui::body(capitalize(estimate.level.description())).wrapping(Wrapping::WordOrGlyph),
                ui::caption(t!(
                    "room-adding-pipeline-typical-25-ms",
                    valor = format!(
                        "{:.0}",
                        estimate.rtt_ms + coroom_session::remote::TYPICAL_PIPELINE_MS
                    )
                ))
                .wrapping(Wrapping::WordOrGlyph)
            ]
            .spacing(space::XXS),
        ]
        .spacing(space::S),
    )
}

pub(super) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect::<String>() + ".",
        None => String::new(),
    }
}

pub(super) fn reconnect_text(app: &App, reconnecting: &Reconnecting) -> String {
    let wait = reconnecting.at.saturating_duration_since(app.now);
    if wait.is_zero() {
        t!(
            "room-lost-connection-reconnecting-attempt",
            attempt = reconnecting.attempt,
            of = reconnecting.of
        )
    } else {
        t!(
            "room-lost-connection-reconnecting-in",
            valor = format!("{:.0}", wait.as_secs_f64().ceil()),
            attempt = reconnecting.attempt,
            of = reconnecting.of
        )
    }
}

pub(super) fn reconnect_banner<'a>(
    app: &'a App,
    reconnecting: &'a Reconnecting,
) -> Element<'a, Message> {
    ui::banner(
        Tone::Warning,
        reconnect_text(app, reconnecting),
        Some((t!("room-retry-already"), on(Msg::Reconnect))),
    )
}
