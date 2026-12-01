use super::*;

pub(super) fn speaking_tag<'a>() -> Element<'a, Message> {
    coroom_ui::tag::live(t!("host-talking"))
}

pub(super) fn name_line<'a>(name: String, tags: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    Row::new()
        .push(ui::one_line(name, ui::strong))
        .extend(tags)
        .spacing(space::XS)
        .align_y(Alignment::Center)
        .into()
}

pub(super) fn facts_line<'a>(facts: String, compact: bool) -> Element<'a, Message> {
    if !compact {
        return ui::one_line(facts, ui::secondary)
            .width(Length::Fill)
            .into();
    }
    container(
        ui::secondary(facts)
            .line_height(iced_core::text::LineHeight::Absolute(ui::px(FACTS_LINE)))
            .wrapping(Wrapping::WordOrGlyph),
    )
    .width(Length::Fill)
    .height(Length::Fixed(2.0 * FACTS_LINE))
    .clip(true)
    .into()
}

pub(super) const FACTS_LINE: f32 = 18.0;

pub(super) fn latency_badge<'a>(rtt_ms: Option<f64>, with_tip: bool) -> Element<'a, Message> {
    let (tone, value, tip) = match rtt_ms {
        Some(rtt) => {
            let (value, level) = stats::latency(rtt);
            (
                quality_tone(level),
                value,
                t!("host-latency-detail", level = quality_label(level)),
            )
        }
        None => (
            Tone::Neutral,
            "— ms".to_owned(),
            t!("host-latency-measuring").to_owned(),
        ),
    };
    let line = |value: String| ui::badge_text(value).wrapping(Wrapping::None);
    let badge = ui::status_badge_steady(
        tone,
        line(value),
        [line(stats::LATENCY_WIDEST.to_owned()).into()],
        false,
    );
    if with_tip {
        ui::with_tooltip(badge, tip)
    } else {
        badge
    }
}

pub(super) fn mute_button<'a>(voice: Option<bool>, compact: bool) -> Element<'a, Message> {
    if compact {
        return match voice {
            None => ui::icon_button(Icon::MicOff, t!("app-without-microphone"), None),
            Some(true) => ui::icon_button(
                Icon::MicOff,
                t!("host-unmute-your-microphone"),
                Some(on(Msg::SelfMute(false))),
            ),
            Some(false) => ui::icon_button(
                Icon::Mic,
                t!("host-mute-you"),
                Some(on(Msg::SelfMute(true))),
            ),
        };
    }
    match voice {
        None => ui::button_with(
            Kind::Normal,
            t!("app-without-microphone"),
            Some(Icon::MicOff),
            None,
        )
        .into(),
        Some(true) => ui::with_tooltip(
            ui::button_with(
                Kind::Normal,
                t!("host-unmute"),
                Some(Icon::MicOff),
                Some(on(Msg::SelfMute(false))),
            ),
            t!("host-unmute-your-microphone"),
        ),
        Some(false) => ui::with_tooltip(
            ui::button_with(
                Kind::Normal,
                t!("host-mute"),
                Some(Icon::Mic),
                Some(on(Msg::SelfMute(true))),
            ),
            t!("host-mute-you"),
        ),
    }
}

pub(super) fn trailing<'a>(content: Element<'a, Message>, compact: bool) -> Element<'a, Message> {
    ui::reserve(
        [
            latency_badge(None, false),
            mute_button(None, compact),
            mute_button(Some(true), compact),
            mute_button(Some(false), compact),
        ],
        Some(content),
    )
    .align_x(Horizontal::Right)
    .into()
}
